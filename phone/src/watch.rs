//! One thread that notices when the saved work changes. It reads it again for
//! the pages that are open and sends alerts to phones whose owner asked for
//! them. With neither it reads nothing.
use crate::{
    Res,
    board::{self, Card, Known, Stand},
    push::{self, Sent},
    store::{self, Push, now},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    fs,
    os::unix::fs::MetadataExt,
    sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError},
    thread,
    time::{Duration, Instant},
};

/// A run has to need its owner for this long. Between two requests it only
/// seems to.
const SETTLE: Duration = Duration::from_secs(15);
const LISTENING: Duration = Duration::from_secs(45);

#[derive(Default)]
struct Inner {
    version: u64,
    view: Option<Arc<Value>>,
    late: HashSet<String>,
    names: HashMap<i64, String>,
    /// Why the work could not be read last time.
    trouble: String,
    heard: Option<Instant>,
    /// Somebody wants a fresh look now.
    asked: bool,
}

#[derive(Default)]
pub struct Watch {
    inner: Mutex<Inner>,
    bell: Condvar,
}

/// What alerts were already sent for, kept over a restart.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Told {
    /// When the work was last looked at. 0 before the first time.
    at: i64,
    stands: HashMap<String, Stand>,
}

type Mark = Vec<Option<(u64, i64, i64)>>;

/// Changes whenever anything is saved, and sometimes when nothing is.
fn saved() -> Mark {
    let Ok(library) = store::library() else {
        return vec![];
    };
    ["workbench.sqlite3", "workbench.sqlite3-wal"]
        .iter()
        .map(|n| {
            let m = fs::metadata(library.join(n)).ok()?;
            Some((m.len(), m.mtime(), m.mtime_nsec()))
        })
        .collect()
}

impl Watch {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Look again soon, because something here was just changed.
    pub fn nudge(&self) {
        self.lock().asked = true;
        self.bell.notify_all();
    }

    /// The overview, as soon as it is another one than `after`, or as it is
    /// once `patience` is over.
    pub fn view(&self, after: u64, patience: Duration) -> Res<(u64, Arc<Value>)> {
        let until = Instant::now() + patience;
        let mut inner = self.lock();
        // Nobody listened for a while, so what is here may be old.
        let old = inner.heard.is_none_or(|h| h.elapsed() > LISTENING);
        if old {
            (inner.view, inner.asked) = (None, true);
            inner.trouble.clear();
        }
        inner.heard = Some(Instant::now());
        self.bell.notify_all();
        loop {
            let left = until.saturating_duration_since(Instant::now());
            if let Some(view) = &inner.view
                && (inner.version != after || left.is_zero())
            {
                return Ok((inner.version, view.clone()));
            }
            if !inner.trouble.is_empty() {
                return Err(inner.trouble.clone());
            }
            if left.is_zero() && inner.view.is_none() && !old {
                return Err("Formation has not answered yet. Look again soon.".into());
            }
            let wait = left.max(Duration::from_secs(u64::from(inner.view.is_none())));
            inner = self
                .bell
                .wait_timeout(inner, wait.max(Duration::from_millis(50)))
                .unwrap_or_else(PoisonError::into_inner)
                .0;
            if inner.view.is_none() && Instant::now() > until + Duration::from_secs(45) {
                return Err("Formation has not answered yet. Look again soon.".into());
            }
        }
    }

    pub fn late(&self, run: &str) -> bool {
        self.lock().late.contains(run)
    }

    pub fn name(&self, project: i64) -> String {
        self.lock().names.get(&project).cloned().unwrap_or_default()
    }

    fn publish(&self, look: Res<board::Look>) -> Vec<Card> {
        let mut inner = self.lock();
        let cards = match look {
            Ok(look) => {
                if inner.view.as_deref() != Some(&look.view) {
                    // Later than any version before a restart.
                    inner.version = (inner.version + 1).max(now() as u64 * 1000);
                    inner.view = Some(Arc::new(look.view));
                }
                inner.trouble.clear();
                inner.late = look.late.into_iter().collect();
                inner.names = look.names;
                look.cards
            }
            Err(why) => {
                (inner.trouble, inner.view) = (why, None);
                vec![]
            }
        };
        self.bell.notify_all();
        cards
    }

    pub fn start(self: &Arc<Self>) {
        let watch = self.clone();
        thread::spawn(move || watch.run());
    }

    fn run(&self) {
        let mut known = Known::default();
        let mut told = store::load::<Told>("alerts.json").unwrap_or_default();
        let mut waiting = HashMap::<String, (i64, Instant)>::new();
        let (mut seen, mut looked) = (Mark::new(), None::<Instant>);
        // Something saved while it was read shows at the second look.
        let mut twice = false;
        loop {
            let (listening, asked) = {
                let inner = self.lock();
                let mut inner = self
                    .bell
                    .wait_timeout_while(inner, Duration::from_secs(1), |i| !i.asked)
                    .unwrap_or_else(PoisonError::into_inner)
                    .0;
                let listening = inner.heard.is_some_and(|h| h.elapsed() < LISTENING);
                (listening, std::mem::take(&mut inner.asked))
            };
            let phones: Vec<(String, Push)> = store::read()
                .map(|s| s.devices)
                .unwrap_or_default()
                .into_iter()
                .filter(|d| d.seen + store::IDLE > now())
                .filter_map(|d| Some((d.id, d.push?)))
                .collect();
            if !listening && phones.is_empty() && !asked {
                // The next phone hears of what comes, not of what was.
                told = Told::default();
                continue;
            }
            let since = looked.map_or(Duration::MAX, |l| l.elapsed());
            let calm = Duration::from_secs(if listening { 30 } else { 120 });
            let moved = saved() != seen;
            let due = asked
                || since > calm
                || since > Duration::from_secs(3) && (moved || twice || !waiting.is_empty());
            if !due {
                continue;
            }
            twice = moved || asked;
            let look = board::look(&mut known);
            (seen, looked) = (saved(), Some(Instant::now()));
            let well = look.is_ok();
            let cards = self.publish(look);
            if !well || phones.is_empty() {
                continue;
            }
            let news = news(&mut told, &mut waiting, &cards);
            // Saved first. An alert lost in a crash is better than one that
            // comes again with every restart.
            if store::save("alerts.json", &told).is_ok() && !news.is_empty() {
                thread::spawn(move || tell(&phones, &news));
            }
        }
    }
}

/// What to alert for since the last look.
fn news(
    told: &mut Told,
    waiting: &mut HashMap<String, (i64, Instant)>,
    cards: &[Card],
) -> Vec<Card> {
    let first = told.at == 0;
    let mut news = vec![];
    let mut stands = HashMap::new();
    for card in cards {
        let before = told.stands.get(&card.id).copied();
        let mut stand = card.stand;
        // One that only now came into the list again is no news.
        let old = before.is_none() && card.updated < told.at - 300;
        let fresh = !first && !old && !card.simulated && before != Some(stand);
        if stand == Stand::You && fresh {
            let (at, since) = waiting
                .entry(card.id.clone())
                .or_insert((card.updated, Instant::now()));
            if *at != card.updated {
                (*at, *since) = (card.updated, Instant::now());
            }
            if since.elapsed() < SETTLE {
                // Keep what was said last, so it is looked at again.
                stand = before.unwrap_or(Stand::Working);
            } else {
                waiting.remove(&card.id);
                news.push(card.clone());
            }
        } else {
            waiting.remove(&card.id);
            let back = matches!(before, Some(Stand::Done));
            if fresh && (stand == Stand::Ready && !back || stand == Stand::Ended) {
                news.push(card.clone());
            }
        }
        stands.insert(card.id.clone(), stand);
    }
    waiting.retain(|id, _| stands.contains_key(id));
    *told = Told { at: now(), stands };
    news
}

/// The words of one alert. Goals and projects are named only where the owner
/// of the phone wanted that, because a locked screen shows them.
fn message(news: &[Card], names: bool) -> Value {
    let many = |stand, one: &str, more: &str| match news.iter().filter(|c| c.stand == stand).count()
    {
        0 => None,
        1 => Some(format!("1 {one}.")),
        n => Some(format!("{n} {more}.")),
    };
    let counts: Vec<String> = [
        many(Stand::You, "run needs you", "runs need you"),
        many(Stand::Ready, "result is ready", "results are ready"),
        many(
            Stand::Ended,
            "run ended without a result",
            "runs ended without a result",
        ),
    ]
    .into_iter()
    .flatten()
    .collect();
    let (tag, open) = match news {
        [one] => (one.id.clone(), format!("/#run/{}", one.id)),
        _ => ("several".into(), "/".into()),
    };
    let (title, body) = match news {
        [one] if names => (
            counts.join(" ").trim_end_matches('.').to_owned() + " in " + &one.name,
            one.goal
                .chars()
                .filter(|c| !crate::wb::hidden(*c))
                .take(140)
                .collect(),
        ),
        _ => ("Formation".into(), counts.join(" ")),
    };
    json!({"title": title, "body": body, "tag": tag, "open": open})
}

fn tell(phones: &[(String, Push)], news: &[Card]) {
    let urgent = news.iter().any(|c| c.stand == Stand::You);
    thread::scope(|all| {
        for (id, push) in phones {
            all.spawn(move || {
                let text = message(news, push.names);
                // The same alert replaces itself on the phone, so one that may
                // have arrived can be sent again.
                for pause in [0, 30, 120, 600] {
                    thread::sleep(Duration::from_secs(pause));
                    match deliver(id, push, &text, urgent) {
                        Ok(Sent::Not) => {}
                        _ => break,
                    }
                }
            });
        }
    });
}

/// Send one alert, and forget a subscription its browser took back.
pub fn deliver(id: &str, push: &Push, text: &Value, urgent: bool) -> Res<Sent> {
    let sent = push::send(push, text, urgent)?;
    if sent == Sent::Gone {
        store::change(|s| {
            for d in s.devices.iter_mut().filter(|d| d.id == id) {
                d.push.take_if(|p| p.endpoint == push.endpoint);
            }
            Ok(())
        })?;
    }
    Ok(sent)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(id: &str, stand: Stand, updated: i64) -> Card {
        Card {
            id: id.into(),
            project: 1,
            name: "Calculator".into(),
            goal: "Add triple.".into(),
            stand,
            line: String::new(),
            updated,
            simulated: false,
            late: false,
        }
    }

    #[test]
    fn each_change_is_told_once_and_a_short_wait_is_not() {
        let (mut told, mut waiting) = (Told::default(), HashMap::new());
        let t = now();
        let mut look = |cards: &[Card]| news(&mut told, &mut waiting, cards).len();
        // What was there before is no news.
        assert_eq!(
            look(&[card("a", Stand::Ready, t), card("b", Stand::Working, t)]),
            0
        );
        assert_eq!(
            look(&[card("a", Stand::Ready, t), card("b", Stand::Ready, t)]),
            1
        );
        assert_eq!(
            look(&[card("a", Stand::Ready, t), card("b", Stand::Ready, t)]),
            0
        );
        // On a branch and back again says nothing.
        assert_eq!(look(&[card("b", Stand::Done, t)]), 0);
        assert_eq!(look(&[card("b", Stand::Ready, t)]), 0);
        // One that started and ended between two looks is told.
        assert_eq!(look(&[card("c", Stand::Ended, t)]), 1);
        // One from long ago that came into the list is not.
        assert_eq!(look(&[card("d", Stand::Ready, t - 9000)]), 0);
        // It only seems to need somebody between two requests.
        assert_eq!(look(&[card("e", Stand::You, t)]), 0);
        assert_eq!(look(&[card("e", Stand::Working, t)]), 0);
        assert_eq!(look(&[card("e", Stand::You, t)]), 0);
        let Some((_, since)) = waiting.get_mut("e") else {
            panic!("it is not being watched")
        };
        *since = Instant::now().checked_sub(SETTLE).unwrap();
        let again = [card("e", Stand::You, t)];
        assert_eq!(news(&mut told, &mut waiting, &again).len(), 1);
        assert_eq!(news(&mut told, &mut waiting, &again).len(), 0);
    }

    #[test]
    fn a_locked_screen_shows_counts_unless_its_owner_wants_names() {
        let one = [card("a", Stand::Ready, 1)];
        let plain = message(&one, false);
        assert_eq!(plain["body"], "1 result is ready.");
        assert!(!plain.to_string().contains("triple") && !plain.to_string().contains("Calc"));
        let named = message(&one, true);
        assert_eq!(named["title"], "1 result is ready in Calculator");
        assert_eq!(named["body"], "Add triple.");
        let many = [one[0].clone(), card("b", Stand::You, 1)];
        let text = message(&many, true);
        assert_eq!(text["body"], "1 run needs you. 1 result is ready.");
        assert_eq!(text["open"], "/");
    }
}
