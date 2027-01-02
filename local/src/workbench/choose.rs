//! Which model answers a request, when the owner left that to Formation.
//!
//! The choice is made again for every request, from what each route says it
//! offers, what this project's own runs came to, how large the request is,
//! how much of an allowance is left and what a model costs. It takes only the
//! routes the owner's policy allows. An API account is one of them only when
//! the owner named it, so running out of a subscription never turns into a
//! bill. Every choice carries its reason, and nothing here sends project text.
use super::{consult, cycle, now, own, parts, ready, scorecard};
use crate::{Result, Store, api, bench::*, budget, live, meter, native, protocol::Origin, scores};
use rusqlite::{Connection, OptionalExtension, params};
use std::cmp::Reverse;

/// A route's list is read again after a day, and a failed read is tried again
/// after ten minutes.
const FRESH: i64 = 24 * 3600;
const AGAIN: i64 = 600;
/// A report of used allowance says nothing once its shortest window is over.
const REPORTED: i64 = 5 * 3600;
/// A plan with this much used is spared while another route will do.
const TIGHT: u8 = 80;
/// What a request adds around the run's own data.
const RULES: usize = 8 * 1024;
/// Reading this much is harder than the request itself.
const LARGE: usize = 150 * 1024;

pub(super) const CLIENTS: [Client; 12] = Client::ROUTES;

/// How much a model is trusted with before this project has results of its
/// own. A starting assumption from its maker's own line-up, not a measurement.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Level {
    Small,
    Middle,
    Large,
    Largest,
}

/// None for a model this version does not know. It is never picked by itself.
fn level(client: Client, model: &str) -> Option<Level> {
    // Whatever the owner installed. It is asked only where they allowed it.
    if client == Client::Ollama {
        return Some(Level::Small);
    }
    // Its models have names of their own, and the list is short.
    if client == Client::Abliteration {
        return Some(if model.starts_with("arlen-") {
            Level::Large
        } else {
            Level::Middle
        });
    }
    let model = &plain_model(model);
    let family = |names: &[&str]| names.iter().any(|n| model.contains(n));
    if !["claude-", "gpt-", "gemini-", "grok-"]
        .iter()
        .any(|maker| model.starts_with(maker))
    {
        None
    } else if family(&["-haiku", "-luna", "-hydrogen-low", "-flash"]) {
        Some(Level::Small)
    } else if family(&["-sonnet", "-terra", "-hydrogen-medium"]) || model.ends_with("-hydrogen") {
        Some(Level::Middle)
    } else if family(&[
        "-opus",
        "-sol",
        "-hydrogen-high",
        "-hydrogen-xhigh",
        "-neon",
        "grok-4-",
    ]) {
        Some(Level::Large)
    } else if family(&["-fable", "-astra", "-carbon", "grok-5"]) {
        Some(Level::Largest)
    } else {
        None
    }
}

/// What a request needs.
struct Need<'a> {
    request: &'a str,
    bytes: usize,
    /// An earlier reply or change did not stand, so more is asked for.
    harder: bool,
    /// Who wrote the change a review is about.
    authors: Vec<String>,
    /// The one reviewer the owner named, who must not have written the change.
    reviewer: Option<Advisor>,
    /// Someone must be left to review what is written.
    reviewed: bool,
    /// Pictures that go with it.
    pictures: usize,
    /// What the owner thinks best at this request.
    prefer: Vec<&'a Preferred>,
}

impl Need<'_> {
    /// Whether the owner asked for this model here. After a try that did not
    /// work it has to fit like any other.
    fn prefers(&self, model: &str) -> bool {
        self.prefer.iter().any(|p| p.matches(model))
    }

    fn level(&self) -> Level {
        let base = match self.request {
            "evidence" | "review" | "question" if self.bytes <= LARGE => Level::Small,
            _ => Level::Middle,
        };
        match (base, self.harder) {
            (Level::Small, true) => Level::Middle,
            (_, true) => Level::Large,
            _ => base,
        }
    }

    fn name(&self) -> &str {
        named(self.request)
    }
}

fn named(request: &str) -> &str {
    match request {
        "evidence" => "finding the files",
        "criteria" => "acceptance criteria",
        "change" => "a change",
        "review" => "a review",
        "split" => "splitting the goal",
        "survey" => "finding work",
        "question" => "a question",
        _ => "a request",
    }
}

#[derive(Clone, Debug)]
struct Candidate {
    advisor: Advisor,
    level: Level,
    /// List price for a request of about this size, where it is known. For a
    /// subscription it only helps to say how heavy the model is.
    likely: Option<i64>,
    /// Micro-dollars the request could cost at most. None when included.
    most: Option<i64>,
    used: Option<u8>,
    score: Option<Score>,
}

impl Candidate {
    /// How heavy it is: its family first, then its price. A client can offer a
    /// version whose price this program does not know, and that says nothing
    /// about how heavy it is.
    fn weight(&self) -> (Level, i64) {
        (self.level, self.likely.unwrap_or(i64::MAX))
    }

    /// The level this project's own results support.
    fn earned(&self, request: &str) -> Level {
        let Some(s) = &self.score else {
            return self.level;
        };
        let rate = |hits, total| {
            scores::estimate(hits, total)
                .interval
                .filter(|_| total >= scorecard::MIN_RUNS)
        };
        // Replies that cannot be read are no use, whoever wrote them.
        if rate(s.unusable, s.requests).is_some_and(|[low, _]| low >= 30) {
            return Level::Small;
        }
        match rate(s.first, s.runs).filter(|_| request == "change") {
            Some([low, _]) if low >= 60 => self.level.max(Level::Middle),
            Some([_, high]) if high < 50 => Level::Small,
            _ => self.level,
        }
    }
}

/// How long a line that may be read aloud can be.
pub(super) const SPOKEN: usize = 299;

/// Why routes cannot be asked, each reason once with everyone it holds for.
/// Reasons that do not fit in `room` are only counted.
fn not_ready(offers: &[Offer], room: usize) -> String {
    let mut why: Vec<(&str, Vec<&str>)> = vec![];
    for o in offers.iter().filter(|o| !o.ready) {
        match why.iter_mut().find(|(note, _)| *note == o.note) {
            Some((_, who)) => who.push(o.client.name()),
            None => why.push((&o.note, vec![o.client.name()])),
        }
    }
    let total: usize = why.iter().map(|(_, who)| who.len()).sum();
    let rest = |n: usize| match n {
        0 => String::new(),
        1 => " One more is not ready.".into(),
        n => format!(" {n} more are not ready."),
    };
    let (mut say, mut told) = (String::new(), 0);
    for (note, who) in why {
        let line = format!(" {}: {note}", who.join(", "));
        let left = rest(total - told - who.len());
        if say.len() + line.len() + left.len() <= room {
            say.push_str(&line);
            told += who.len();
        }
    }
    say + &rest(total - told)
}

/// The best of these for a request, and why. `lead` is whoever this project's
/// results put clearly ahead for changes.
fn best(
    need: &Need,
    mut all: Vec<Candidate>,
    lead: Option<&(Advisor, String)>,
) -> std::result::Result<(Candidate, String), String> {
    if all.is_empty() {
        return Err("No route it may take is ready.".into());
    }
    all.retain(|c| need.authors.iter().all(|by| c.advisor.independent(by)));
    if all.is_empty() {
        return Err("Every model it may ask wrote part of this change.".into());
    }
    if need.request == "change" {
        if let Some(reviewer) = &need.reviewer {
            all.retain(|c| reviewer.independent(&c.advisor.label()));
            if all.is_empty() {
                return Err(format!(
                    "Only {} is available, and it is the reviewer.",
                    reviewer.label()
                ));
            }
        } else if need.reviewed {
            let judged = |c: &Candidate| {
                all.iter()
                    .any(|o| o.advisor.independent(&c.advisor.label()))
            };
            let some: Vec<Candidate> = all.iter().filter(|c| judged(c)).cloned().collect();
            if !some.is_empty() {
                all = some;
            }
        }
    }
    let wants = need.level();
    let liked = |c: &Candidate| need.prefers(&c.advisor.model);
    let fits = |c: &Candidate| c.earned(need.request) >= wants || liked(c) && !need.harder;
    let tight = |c: &Candidate| c.used.is_some_and(|u| u >= TIGHT);
    let near = |c: &Candidate| {
        need.authors
            .iter()
            .filter_map(|by| Advisor::parse(by))
            .any(|a| !a.maker().is_empty() && a.maker() == c.advisor.maker())
    };
    let led = lead.filter(|_| need.request == "change" && !need.harder);
    let picked = match led.and_then(|(who, _)| all.iter().find(|c| c.advisor == *who)) {
        Some(c) => c,
        None => all
            .iter()
            .min_by_key(|c| {
                // What fits first, then the strongest of the rest. Among those
                // that fit: an allowance with room, no bill, what the owner
                // prefers, another company than the author's, the lightest,
                // then the most room.
                let short = if fits(c) {
                    Reverse(None)
                } else {
                    Reverse(Some(c.earned(need.request)))
                };
                (
                    !fits(c),
                    short,
                    tight(c),
                    c.most.is_some(),
                    !liked(c),
                    near(c),
                    c.weight(),
                    c.used.unwrap_or(0),
                )
            })
            .expect("one is left"),
    };
    let label = picked.advisor.label();
    let mut why = if let Some((_, why)) = led.filter(|(who, _)| *who == picked.advisor) {
        format!("Chosen from results: {why}")
    } else if !fits(picked) {
        format!(
            "Chosen as the strongest there is. Nothing available is rated for {}.",
            need.name()
        )
    } else if liked(picked) {
        format!("Chosen because you prefer it for {}.", need.name())
    } else {
        match all.iter().filter(|c| fits(c)).count() {
            1 => format!(
                "Chosen as the only one available that fits {}.",
                need.name()
            ),
            n => {
                let lighter = |c: &&Candidate| fits(c) && c.weight() < picked.weight();
                if all.iter().any(|c| lighter(&c) && tight(c)) {
                    format!(
                        "Chosen from {n} that fit {}, to spare a plan that is nearly used.",
                        need.name()
                    )
                } else if all.iter().any(|c| lighter(&c) && c.most.is_some()) {
                    format!(
                        "Chosen from {n} that fit {}, because your subscription includes it.",
                        need.name()
                    )
                } else if all.iter().any(|c| lighter(&c) && near(c)) {
                    format!(
                        "Chosen from {n} that fit {}, because another company's model wrote the change.",
                        need.name()
                    )
                } else {
                    format!("Chosen as the lightest of {n} that fit {}.", need.name())
                }
            }
        }
    };
    if let Some(s) = picked
        .score
        .as_ref()
        .filter(|s| need.request == "change" && s.runs > 0 && !why.contains("results"))
    {
        why.push_str(&format!(
            " {} of its {} first changes here were verified.",
            s.first, s.runs
        ));
    }
    if need.harder {
        why.push_str(" An earlier try did not work, so it looked for a stronger one.");
    }
    if let Some(most) = picked.most {
        why.push_str(&format!(
            " {label} costs money, at most ${} for this request.",
            budget::usd(most)
        ));
    }
    Ok((picked.clone(), why))
}

fn origin(client: Client) -> Option<Origin> {
    match client {
        Client::Codex => Some(Origin::Codex),
        Client::Claude => Some(Origin::ClaudeCode),
        Client::Gemini => Some(Origin::Gemini),
        _ => None,
    }
}

/// Whether a route could be asked now, without contacting anyone: how many
/// requests its owner's daily limit leaves, or why not.
fn open(client: Client, accounts: &[Account]) -> std::result::Result<Option<u32>, String> {
    let off = |why: &str| Err(why.to_owned());
    if let Some(provider) = client.metered() {
        return match accounts.iter().find(|a| a.provider == provider) {
            Some(a) if !a.enabled => off("The account is off."),
            Some(a) if !a.blocked.is_empty() => {
                Err(format!("The account is paused. {}", a.blocked))
            }
            Some(_) => Ok(None),
            None => off("There is no account yet."),
        };
    }
    if client == Client::Ollama {
        return own::models().map(|_| None).map_err(|e| e.to_string());
    }
    if !Store::private_root().is_ok_and(|root| ready::connected(&root, client)) {
        return off("It is not signed in for Formation.");
    }
    match origin(client) {
        Some(origin) => native::left(origin).map_err(|e| e.to_string()),
        // Grok Build reports its plan itself before every question.
        None if client == Client::Grok => match native::grok_rests() {
            Ok(Some(at)) => Err(format!(
                "Its plan has no room now. It can be asked again after {}.",
                native::clock(at)
            )),
            Ok(None) => Ok(None),
            Err(e) => Err(e.to_string()),
        },
        None => off("It is not a route."),
    }
}

type Saved = (Vec<String>, String, Option<i64>, i64, Option<u8>, i64);

fn saved(db: &Connection, client: Client) -> Result<Saved> {
    let row = db
        .query_row(
            "SELECT models,note,read,tried,used,coalesce(used_at,0) FROM offers WHERE client=?",
            [client.name()],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                ))
            },
        )
        .optional()?;
    Ok(match row {
        Some((models, note, read, tried, used, at)) => {
            (serde_json::from_str(&models)?, note, read, tried, used, at)
        }
        None => (vec![], String::new(), None, 0, None, 0),
    })
}

/// Ask a route which models it offers and keep the answer. A failure keeps
/// the last list and says so.
fn read(db: &Connection, client: Client, accounts: &[Account]) -> Result<()> {
    let found = match (origin(client), client.metered()) {
        _ if client == Client::Ollama => own::models(),
        _ if client == Client::Grok => live::grok::models(),
        (Some(origin), _) => live::models(origin),
        (_, Some(provider)) => accounts
            .iter()
            .find(|a| a.provider == provider)
            .ok_or_else(|| "There is no account yet.".into())
            .and_then(|a| api::models(provider, &a.key_file)),
        _ => return Ok(()),
    };
    let found = found.and_then(|all| {
        // Only what could be asked for by name, and for a bill only what has
        // a known price.
        let kept: Vec<String> = all
            .into_iter()
            .filter(|m| {
                let named = Advisor {
                    client,
                    model: m.clone(),
                };
                !m.is_empty() && consult::check(&named).is_ok()
            })
            // A router lists the models of every maker.
            .take(512)
            .collect();
        if kept.is_empty() {
            return Err("It listed no model Formation can ask for.".into());
        }
        Ok(kept)
    });
    let now = now();
    match found {
        Ok(models) => db.execute(
            "INSERT INTO offers(client,models,read,tried) VALUES(?1,?2,?3,?3)
             ON CONFLICT(client) DO UPDATE SET models=?2,note='',read=?3,tried=?3",
            params![client.name(), serde_json::to_string(&models)?, now],
        )?,
        Err(e) => {
            let e = e.to_string();
            let note = if cycle::plain(&e, 160) {
                e
            } else {
                "Its list of models could not be read.".into()
            };
            db.execute(
                "INSERT INTO offers(client,note,tried) VALUES(?1,?2,?3)
                 ON CONFLICT(client) DO UPDATE SET note=?2,tried=?3",
                params![client.name(), note, now],
            )?
        }
    };
    Ok(())
}

/// Keep what a client said about its plan while it answered.
pub(super) fn allowance(db: &Connection, client: Client, used: Option<u8>) -> Result<()> {
    if let Some(used) = used.filter(|u| *u <= 100) {
        db.execute(
            "INSERT INTO offers(client,used,used_at) VALUES(?1,?2,?3)
             ON CONFLICT(client) DO UPDATE SET used=?2,used_at=?3",
            params![client.name(), used, now()],
        )?;
    }
    Ok(())
}

/// Read a route's list when it is old, or when the owner asks for it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Look {
    Never,
    WhenOld,
    Now,
}

fn offer(db: &Connection, client: Client, accounts: &[Account], look: Look) -> Result<Offer> {
    let open = open(client, accounts);
    let mut kept = saved(db, client)?;
    // Asking Ollama leaves nothing to wait for, and models come and go.
    let old =
        client == Client::Ollama || now() - kept.2.unwrap_or(0) > FRESH && now() - kept.3 > AGAIN;
    if open.is_ok() && (look == Look::Now || look == Look::WhenOld && old) {
        read(db, client, accounts)?;
        kept = saved(db, client)?;
    }
    let (models, said, read, _, used, at) = kept;
    let (left, why) = match &open {
        Ok(left) => (*left, said),
        Err(why) => (None, why.clone()),
    };
    let note = if why.is_empty() && models.is_empty() {
        "Its models have not been listed yet.".into()
    } else {
        why
    };
    Ok(Offer {
        client,
        ready: open.is_ok() && !models.is_empty(),
        note,
        models,
        read,
        used: used.filter(|_| now() - at < REPORTED),
        left,
    })
}

fn accounts() -> Vec<Account> {
    match meter::accounts() {
        Ok(View::Accounts { accounts, .. }) => accounts,
        _ => vec![],
    }
}

fn allowed(policy: &Policy, client: Client) -> bool {
    if policy.choosing.among.is_empty() {
        client.subscribed()
    } else {
        policy.choosing.among.contains(&client)
    }
}

/// A route that cannot be given this goal's pictures is not one to choose.
fn sighted(policy: &Policy, mut offer: Offer) -> Offer {
    if policy.pictures() > 0 && offer.client.sees() == Some(false) {
        offer.ready = false;
        offer.note = "It cannot be given pictures.".into();
    }
    offer
}

/// What the attached files add to a request, as a count of bytes.
fn goes_with(policy: &Policy) -> usize {
    let text = policy.attached.iter().filter(|f| !f.picture());
    text.map(|f| f.bytes as usize).sum::<usize>() + policy.pictures() * api::PICTURE_TOKENS
}

/// One start's choices. Results are read once, and routes again each time.
pub(super) struct Chooser {
    scores: Vec<Score>,
    lead: Option<(Advisor, String)>,
    /// Routes that refused this start before anything left the computer.
    tried: Vec<Advisor>,
}

/// Whom to ask and why, or why there is nobody.
pub(super) type Picked = std::result::Result<(Advisor, String), String>;

impl Chooser {
    pub(super) fn new(db: &Connection, project: i64) -> Result<Self> {
        let scores = scorecard::tally(&cycle::histories(db, project, scorecard::DAYS)?);
        let (lead, why) = scorecard::suggest(&scores);
        Ok(Self {
            scores,
            lead: lead.map(|who| (who, why)),
            tried: vec![],
        })
    }

    /// This one refused before anything left, so another may be asked.
    pub(super) fn refused(&mut self, who: &Advisor) {
        self.tried.push(who.clone());
    }

    /// A subscription client refuses for all its models at once, for example
    /// when it is signed out. An API account can refuse only the dear ones,
    /// and Ollama only one of its models.
    fn out(&self, who: &Advisor) -> bool {
        self.tried
            .iter()
            .any(|t| t == who || t.client == who.client && t.client.subscribed())
    }

    fn candidates(&self, project: i64, need: &Need, offers: &[Offer]) -> Vec<Candidate> {
        // One the owner prefers needs no family this version knows.
        let known = |client, model: &str| {
            level(client, model).or_else(|| need.prefers(model).then_some(Level::Middle))
        };
        let mut all = vec![];
        for o in offers.iter().filter(|o| o.ready) {
            for model in &o.models {
                let advisor = Advisor {
                    client: o.client,
                    model: model.clone(),
                };
                let Some(level) = known(o.client, model).filter(|_| !self.out(&advisor)) else {
                    continue;
                };
                if need.pictures > 0 && o.client == Client::Ollama && !own::sees(model) {
                    continue;
                }
                let mut likely = meter::likely(model, need.bytes);
                let most = match o.client.metered() {
                    None => None,
                    // One that does not fit under a ceiling is no candidate.
                    Some(provider) => {
                        let fits = meter::price(provider, model).and_then(|price| {
                            let most = meter::fits(project, &price, need.bytes)?;
                            Ok((price.likely(need.bytes), most))
                        });
                        let Ok((listed, most)) = fits else {
                            continue;
                        };
                        likely = listed.or(likely);
                        Some(most)
                    }
                };
                let label = advisor.label();
                all.push(Candidate {
                    level,
                    likely,
                    most,
                    used: o.used,
                    score: self.scores.iter().find(|s| s.by == label).cloned(),
                    advisor,
                });
            }
        }
        all
    }

    fn choose(&self, project: i64, policy: &Policy, need: &Need, offers: &[Offer]) -> Picked {
        let fixed = |request: &str| policy.choosing.fixed.iter().find(|f| f.request == request);
        if let Some(f) = fixed(need.request) {
            let who = &f.advisor;
            return if self.out(who) {
                Err(format!(
                    "You fixed {} for {}, and nothing stands in for it.",
                    who.label(),
                    need.name()
                ))
            } else if need.authors.iter().any(|by| !who.independent(by)) {
                Err(format!(
                    "You fixed {} for reviews, and it wrote part of this change.",
                    who.label()
                ))
            } else {
                Ok((who.clone(), format!("You fixed it for {}.", need.name())))
            };
        }
        let all = self.candidates(project, need, offers);
        best(need, all, self.lead.as_ref())
            .map(|(c, why)| (c.advisor, why))
            .map_err(|why| {
                let mut say = format!("Nobody can be chosen for {}. {why}", need.name());
                let mut end = String::new();
                if !offers.iter().any(|o| o.client.metered().is_some()) {
                    end.push_str(" No API account was used in its place.");
                }
                end.push_str(" Name someone");
                end.push_str(if need.request == "question" {
                    "."
                } else {
                    ", or reply yourself."
                });
                say.push_str(&not_ready(
                    offers,
                    SPOKEN.saturating_sub(say.len() + end.len()),
                ));
                say + &end
            })
    }

    /// Whom to ask for a run's open request.
    pub(super) fn pick(
        &self,
        db: &Connection,
        view: &RunView,
        reviewer: Option<&Advisor>,
    ) -> Result<Picked> {
        let run = cycle::load(db, &view.id)?;
        let Some(ask) = view.ask.as_deref() else {
            return Err(cycle::NOT_WAITING.into());
        };
        let policy = &run.policy;
        let lost = run
            .memo
            .exchanges
            .iter()
            .any(|e| e.step == view.step && e.reached() && !e.used && !e.stopped);
        let need = Need {
            request: ask.code(),
            bytes: serde_json::to_string(ask)?.len() + RULES + goes_with(policy),
            pictures: policy.pictures(),
            harder: lost || matches!(ask, Ask::Change { attempt, .. } if *attempt > 2),
            authors: match ask {
                Ask::Review { author, .. } => {
                    let mut all: Vec<String> = parts::wrote(&run).map(str::to_owned).collect();
                    all.push(author.clone());
                    all
                }
                _ => vec![],
            },
            reviewer: named_reviewer(policy, reviewer),
            reviewed: policy.review != ReviewRule::Off,
            prefer: preferred(policy, ask.code()),
        };
        let accounts = accounts();
        let offers = CLIENTS
            .into_iter()
            .filter(|c| allowed(policy, *c))
            .map(|c| offer(db, c, &accounts, Look::WhenOld).map(|o| sighted(policy, o)))
            .collect::<Result<Vec<_>>>()?;
        Ok(self.choose(run.project, policy, &need, &offers))
    }
}

impl Chooser {
    /// Whom to ask about a result: someone who did not write it, or else a
    /// writer, which the answer then says.
    pub(super) fn answerer(
        &self,
        db: &Connection,
        run: &cycle::Run,
        policy: &Policy,
        ask: &Ask,
    ) -> Result<Picked> {
        let mut need = Need {
            request: ask.code(),
            bytes: serde_json::to_string(ask)?.len() + RULES,
            // A question goes without the goal's pictures and files.
            pictures: 0,
            harder: false,
            authors: parts::wrote(run).map(str::to_owned).collect(),
            reviewer: None,
            reviewed: false,
            prefer: vec![],
        };
        let accounts = accounts();
        let offers = CLIENTS
            .into_iter()
            .filter(|c| allowed(policy, *c))
            .map(|c| offer(db, c, &accounts, Look::WhenOld))
            .collect::<Result<Vec<_>>>()?;
        let apart = self.choose(run.project, policy, &need, &offers);
        if apart.is_ok() || need.authors.is_empty() {
            return Ok(apart);
        }
        need.authors.clear();
        Ok(self.choose(run.project, policy, &need, &offers))
    }
}

/// When one client's plan has room again, if that is what it waits for.
fn returns(client: Client) -> Option<i64> {
    match origin(client) {
        Some(origin) => native::returns(origin),
        None if client == Client::Grok => native::grok_rests().ok()?,
        None => None,
    }
}

/// When the first route that may answer a run's open request has room in its
/// plan again, if one waits for that. An API account is never waited for.
pub(super) fn returning(view: &RunView) -> Option<i64> {
    let asks = view.ask.as_deref().map_or("", Ask::code);
    let fixed = view.policy.choosing.fixed.iter();
    if let Some(f) = fixed.clone().find(|f| f.request == asks) {
        return returns(f.advisor.client);
    }
    let root = Store::private_root().ok()?;
    CLIENTS
        .into_iter()
        .filter(|c| allowed(&view.policy, *c) && c.subscribed() && ready::connected(&root, *c))
        .filter_map(returns)
        .min()
}

fn preferred<'a>(policy: &'a Policy, request: &str) -> Vec<&'a Preferred> {
    let all = policy.choosing.prefer.iter();
    all.filter(|p| p.request == request).collect()
}

/// The exact reviewer the owner decided on, if there is one.
fn named_reviewer(policy: &Policy, reviewer: Option<&Advisor>) -> Option<Advisor> {
    if policy.review == ReviewRule::Off {
        return None;
    }
    match reviewer {
        Some(r) if r.client != Client::Auto => Some(r.clone()),
        _ => policy
            .choosing
            .fixed
            .iter()
            .find(|f| f.request == "review")
            .map(|f| f.advisor.clone()),
    }
}

/// What every route offers, and whom this policy would ask now. Asks no model.
pub(super) fn choices(
    db: &Connection,
    project: i64,
    policy: &Policy,
    refresh: bool,
) -> Result<View> {
    /// About the size of a request in the live trials.
    const USUAL: usize = 60 * 1024;
    validate_policy(policy)?;
    let accounts = accounts();
    let offers = CLIENTS
        .into_iter()
        .map(|c| {
            let look = match allowed(policy, c) {
                true if refresh => Look::Now,
                true if c == Client::Ollama => Look::WhenOld,
                _ => Look::Never,
            };
            offer(db, c, &accounts, look)
        })
        .collect::<Result<Vec<_>>>()?;
    let may: Vec<Offer> = offers
        .iter()
        .filter(|o| allowed(policy, o.client))
        .cloned()
        .map(|o| sighted(policy, o))
        .collect();
    let chooser = Chooser::new(db, project)?;
    let mut author = vec![];
    let mut choices = vec![];
    // A change comes before its review in this order.
    for request in REQUESTS {
        let need = Need {
            request,
            bytes: USUAL + goes_with(policy),
            pictures: policy.pictures(),
            harder: false,
            authors: if request == "review" {
                author.clone()
            } else {
                vec![]
            },
            reviewer: named_reviewer(policy, None),
            reviewed: policy.review != ReviewRule::Off,
            prefer: preferred(policy, request),
        };
        let (advisor, why) = match chooser.choose(project, policy, &need, &may) {
            Ok((who, why)) => (Some(who), why),
            Err(why) => (None, why),
        };
        if request == "change" {
            author = advisor.iter().map(Advisor::label).collect();
        }
        choices.push(Choice {
            request: request.into(),
            advisor,
            why,
        });
    }
    Ok(View::Choices {
        project,
        offers,
        choices,
    })
}

pub(super) fn say(choices: &[Choice]) -> String {
    let who = |request: &str| {
        choices
            .iter()
            .find(|c| c.request == request)
            .and_then(|c| c.advisor.as_ref())
            .map(Advisor::label)
    };
    match (who("change"), who("review")) {
        (Some(change), Some(review)) => {
            format!("Automatic would ask {change} for a change and {review} for its review.")
        }
        (Some(change), None) => {
            format!("Automatic would ask {change} for a change. Nobody is left to review it.")
        }
        (None, _) => "Automatic has nobody to ask now.".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn need(request: &str) -> Need<'_> {
        Need {
            request,
            bytes: 60_000,
            harder: false,
            authors: vec![],
            reviewer: None,
            reviewed: true,
            pictures: 0,
            prefer: vec![],
        }
    }

    fn may(client: Client, model: &str) -> Candidate {
        Candidate {
            advisor: Advisor {
                client,
                model: model.into(),
            },
            level: level(client, model).unwrap(),
            likely: meter::likely(model, 60_000),
            most: client.metered().map(|_| 1_000_000),
            used: None,
            score: None,
        }
    }

    fn claude() -> Vec<Candidate> {
        [
            "claude-sonnet-5-6",
            "claude-fable-5-2",
            "claude-opus-5-6",
            "claude-haiku-5-5",
        ]
        .map(|m| may(Client::Claude, m))
        .to_vec()
    }

    fn pick(need: &Need, all: Vec<Candidate>) -> (String, String) {
        let (c, why) = best(need, all, None).unwrap();
        assert!(cycle::plain(&why, 400), "{why}");
        (c.advisor.model, why)
    }

    #[test]
    fn what_the_owner_prefers_is_taken_when_it_is_offered() {
        let wish = Preferred {
            request: "change".into(),
            model: "grok-5".into(),
        };
        assert!(wish.matches("grok-5") && wish.matches("grok-5-beta"));
        assert!(!wish.matches("grok-50") && !wish.matches("grok-4.7"));
        let want = || Need {
            prefer: vec![&wish],
            ..need("change")
        };
        // Nobody offers it yet, so the usual choice is made.
        let mut all = claude();
        all.push(may(Client::Grok, "grok-4.7"));
        assert_eq!(pick(&want(), all.clone()).0, "claude-sonnet-5-6");
        // It needs no other change once it is there.
        all.push(may(Client::Grok, "grok-5-beta"));
        let (who, why) = pick(&want(), all.clone());
        assert!(who == "grok-5-beta" && why.contains("you prefer"), "{why}");
        // Preferring a model is no leave to pay for it.
        let mut paid = claude();
        let mut dear = may(Client::OpenaiApi, "gpt-6.2-sol");
        dear.most = Some(1);
        paid.push(dear);
        let sol = Preferred {
            request: "change".into(),
            model: "gpt-6.2-sol".into(),
        };
        let want = Need {
            prefer: vec![&sol],
            ..need("change")
        };
        assert_eq!(pick(&want, paid).0, "claude-sonnet-5-6");
    }

    #[test]
    fn one_plan_with_several_makers_still_finds_another_reviewer() {
        let all = ["claude-opus-5-6", "gpt-6.2-sol", "grok-4.7"]
            .map(|m| may(Client::Grok, m))
            .to_vec();
        let review = Need {
            authors: vec!["Claude Code claude-opus-5-6".into()],
            ..need("review")
        };
        // Both others would do, and this one costs less.
        assert_eq!(pick(&review, all).0, "grok-4.7");
        assert_eq!(level(Client::Grok, "gpt-6.3-astra"), Some(Level::Largest));
        assert_eq!(level(Client::Grok, "gemini-3.8-flash"), Some(Level::Small));
        assert_eq!(level(Client::Grok, "composer-2.5"), None);
        // A router writes the same model in its own way.
        let orca = "anthropic/claude-opus-5.6";
        assert_eq!(level(Client::Orcarouter, orca), Some(Level::Large));
        assert_eq!(level(Client::Orcarouter, "qwen/qwen4-max"), None);
        let routed = Advisor {
            client: Client::Orcarouter,
            model: orca.into(),
        };
        assert!(routed.valid() && !routed.independent("Claude Code claude-opus-5-6"));
        assert!(routed.independent("OrcaRouter grok/grok-4.7"));
        // An agent can reach any maker's model, and so can a plan or a router
        // of several makers when nobody named the model.
        let agent = |model: &str| Advisor {
            client: Client::Agent,
            model: model.into(),
        };
        let claude = agent("mine:anthropic/claude-opus-5.6");
        assert!(!claude.independent("Claude Code claude-opus-5-6"));
        assert!(!claude.independent("OrcaRouter anthropic/claude-opus-5.6"));
        assert!(!claude.independent("Grok Build") && !claude.independent("Claude Code"));
        assert!(claude.independent("Codex") && claude.independent("Grok Build grok-4.7"));
        assert!(!agent("mine:xai/grok-4.7").independent("Grok Build grok-4.7"));
        assert!(!agent("mine").independent("Codex"));
        assert_eq!(claude.maker(), "anthropic");
        assert_eq!(agent("mine:lab/alpha").maker(), "");
        assert_eq!(Advisor::parse(&routed.label()), Some(routed));
    }

    fn scored(mut c: Candidate, first: u32, runs: u32) -> Candidate {
        c.score = Some(Score {
            runs,
            first,
            requests: runs,
            ..Score::default()
        });
        c
    }

    #[test]
    fn each_request_goes_to_the_lightest_model_that_fits_it() {
        for (request, model) in [
            ("evidence", "claude-haiku-5-5"),
            ("criteria", "claude-sonnet-5-6"),
            ("change", "claude-sonnet-5-6"),
            ("split", "claude-sonnet-5-6"),
            ("survey", "claude-sonnet-5-6"),
        ] {
            let (who, why) = pick(&need(request), claude());
            assert_eq!(who, model, "{request}");
            assert!(why.contains("lightest"), "{why}");
        }
        // Size and an earlier failure both ask for more.
        let large = Need {
            bytes: LARGE + 1,
            ..need("evidence")
        };
        assert_eq!(pick(&large, claude()).0, "claude-sonnet-5-6");
        let again = Need {
            harder: true,
            ..need("change")
        };
        let (who, why) = pick(&again, claude());
        assert!(
            who == "claude-opus-5-6" && why.contains("earlier try"),
            "{why}"
        );
        // A version without a known price is still lighter than a larger family.
        let older = [
            "claude-opus-5-5",
            "claude-fable-5-2",
            "claude-sonnet-5-5",
            "claude-haiku-5-5",
        ]
        .map(|m| may(Client::Claude, m))
        .to_vec();
        assert_eq!(meter::likely("claude-sonnet-5-5", 60_000), None);
        let (who, why) = pick(&need("change"), older.clone());
        assert!(
            who == "claude-sonnet-5-5" && why.contains("lightest"),
            "{why}"
        );
        let review = Need {
            authors: vec!["Claude Code claude-sonnet-5-5".into()],
            ..need("review")
        };
        let (who, why) = pick(&review, older);
        assert!(
            who == "claude-haiku-5-5" && why.contains("lightest"),
            "{why}"
        );
        // With nothing rated for it, the strongest there is.
        let (_, why) = pick(
            &need("change"),
            vec![may(Client::Claude, "claude-haiku-5-5")],
        );
        assert!(why.contains("strongest"), "{why}");
        assert_eq!(level(Client::Claude, "claude-example"), None);
        assert_eq!(level(Client::Claude, "my-haiku"), None);
        assert_eq!(level(Client::Ollama, "my-haiku"), Some(Level::Small));
    }

    #[test]
    fn a_review_never_goes_to_an_author_and_prefers_another_company() {
        let by = |author: &str| Need {
            authors: vec![author.into()],
            ..need("review")
        };
        let (who, _) = pick(&by("Claude Code claude-haiku-5-5"), claude());
        assert_eq!(who, "claude-sonnet-5-6");
        // One model reached another way is still the author.
        let own = best(
            &by("Anthropic API claude-haiku-5-5"),
            vec![may(Client::Claude, "claude-haiku-5-5")],
            None,
        );
        assert!(own.unwrap_err().contains("wrote part"));
        let mut all = claude();
        all.push(may(Client::Codex, "gpt-6.1-terra"));
        let (who, why) = pick(&by("Claude Code claude-sonnet-5-6"), all.clone());
        assert!(
            who == "gpt-6.1-terra" && why.contains("another company"),
            "{why}"
        );
        // A change is not written by the only one who could review it.
        let named = Need {
            reviewer: Advisor::parse("Claude Code claude-sonnet-5-6"),
            ..need("change")
        };
        assert_eq!(pick(&named, all).0, "gpt-6.1-terra");
    }

    #[test]
    fn an_included_route_with_room_comes_before_a_bill() {
        let luna = may(Client::OpenaiApi, "gpt-6-luna");
        let mut all = claude();
        all.push(luna.clone());
        let (who, why) = pick(&need("evidence"), all.clone());
        assert!(who == "claude-haiku-5-5" && !why.contains("money"), "{why}");
        // Allowed and the only one that fits, a paid model says what it costs.
        let terra = may(Client::OpenaiApi, "gpt-6.1-terra");
        let (who, why) = pick(
            &need("change"),
            vec![may(Client::Claude, "claude-haiku-5-5"), terra],
        );
        assert!(
            who == "gpt-6.1-terra" && why.contains("at most $1.00"),
            "{why}"
        );
        // A plan that is nearly used is spared while another will do.
        let mut all = claude();
        all.iter_mut().for_each(|c| c.used = Some(92));
        all.push(may(Client::Codex, "gpt-6.2-sol"));
        let (who, _) = pick(&need("change"), all);
        assert_eq!(who, "gpt-6.2-sol");
    }

    #[test]
    fn results_here_outweigh_the_starting_assumption() {
        let haiku = may(Client::Claude, "claude-haiku-5-5");
        let sonnet = may(Client::Claude, "claude-sonnet-5-6");
        let opus = may(Client::Claude, "claude-opus-5-6");
        let among = |h: Candidate, s: Candidate| pick(&need("change"), vec![h, s, opus.clone()]);
        let (who, why) = among(scored(haiku.clone(), 12, 12), sonnet.clone());
        assert!(
            who == "claude-haiku-5-5" && why.contains("12 of its 12"),
            "{why}"
        );
        // Too few runs change nothing.
        let (who, _) = among(scored(haiku.clone(), 7, 7), sonnet.clone());
        assert_eq!(who, "claude-sonnet-5-6");
        let (who, _) = among(haiku.clone(), scored(sonnet.clone(), 1, 12));
        assert_eq!(who, "claude-opus-5-6");
        // A clear lead is followed for changes and for nothing else.
        let lead = (opus.advisor.clone(), "It is ahead.".to_owned());
        let all = vec![haiku, sonnet, opus];
        let (c, why) = best(&need("change"), all.clone(), Some(&lead)).unwrap();
        assert!(c.advisor.model == "claude-opus-5-6" && why.contains("ahead"));
        let (c, _) = best(&need("criteria"), all, Some(&lead)).unwrap();
        assert_eq!(c.advisor.model, "claude-sonnet-5-6");
    }

    #[test]
    fn a_policy_allows_a_bill_only_by_name() {
        let mut policy = Policy::default();
        for c in CLIENTS {
            assert_eq!(allowed(&policy, c), c.subscribed());
        }
        let auto = Advisor {
            client: Client::Auto,
            model: String::new(),
        };
        assert!(!policy.asks(&auto).contains("money"));
        policy.choosing.among = vec![Client::Claude, Client::OpenaiApi];
        assert!(allowed(&policy, Client::OpenaiApi) && !allowed(&policy, Client::AnthropicApi));
        assert!(!allowed(&policy, Client::Codex));
        assert!(policy.asks(&auto).contains("OpenAI API (costs money)"));
        assert!(validate_policy(&policy).is_ok());
        policy.choosing.among.push(Client::Claude);
        assert!(validate_policy(&policy).is_err());
        policy.choosing.among = vec![Client::Auto];
        assert!(validate_policy(&policy).is_err());
        policy.choosing.among.clear();
        policy.choosing.fixed = vec![Fixed {
            request: "review".into(),
            advisor: auto,
        }];
        assert!(validate_policy(&policy).is_err());
    }

    #[test]
    fn a_refusal_stays_short_enough_to_hear() {
        let offer = |client, note: &str| Offer {
            client,
            ready: false,
            note: note.into(),
            models: vec![],
            read: None,
            used: None,
            left: None,
        };
        let paused = "Provider paused in Subscriptions.";
        let mut offers = vec![
            offer(Client::Claude, paused),
            offer(Client::Codex, paused),
            offer(Client::Gemini, "It is not signed in for Formation."),
        ];
        assert_eq!(
            not_ready(&offers, 200),
            " Claude Code, Codex: Provider paused in Subscriptions. \
             Gemini: It is not signed in for Formation."
        );
        assert_eq!(
            not_ready(&offers, 90),
            " Claude Code, Codex: Provider paused in Subscriptions. One more is not ready."
        );
        // Every route with a reason of its own still fits.
        offers = Client::ROUTES
            .iter()
            .map(|c| {
                offer(
                    *c,
                    &format!("{} did not say when it can be asked.", c.name()),
                )
            })
            .collect();
        let chooser = Chooser {
            scores: vec![],
            lead: None,
            tried: vec![],
        };
        let why = chooser
            .choose(1, &Policy::default(), &need("criteria"), &offers)
            .unwrap_err();
        assert!(
            why.len() < 300 && why.contains("more are not ready."),
            "{why}"
        );
        assert!(why.ends_with("Name someone, or reply yourself."), "{why}");
    }

    #[test]
    fn a_fixed_model_has_no_stand_in() {
        let sonnet = Advisor::parse("Claude Code claude-sonnet-5-6").unwrap();
        let mut policy = Policy::default();
        policy.choosing.fixed = vec![Fixed {
            request: "change".into(),
            advisor: sonnet.clone(),
        }];
        let mut chooser = Chooser {
            scores: vec![],
            lead: None,
            tried: vec![],
        };
        let offers = [
            (Client::Claude, "claude-sonnet-5-6"),
            (Client::Codex, "gpt-6.2-sol"),
        ]
        .map(|(client, model)| Offer {
            client,
            ready: true,
            note: String::new(),
            models: vec![model.into()],
            read: None,
            used: None,
            left: None,
        });
        let ask = |c: &Chooser, request| c.choose(1, &policy, &need(request), &offers);
        assert_eq!(ask(&chooser, "change").unwrap().0, sonnet);
        assert_eq!(ask(&chooser, "criteria").unwrap().0, sonnet);
        // Another client takes over only for what was not fixed.
        chooser.refused(&sonnet);
        assert!(ask(&chooser, "change").unwrap_err().contains("stands in"));
        assert_eq!(ask(&chooser, "criteria").unwrap().0.model, "gpt-6.2-sol");
        chooser.refused(&Advisor::parse("Codex gpt-6.2-sol").unwrap());
        let why = ask(&chooser, "criteria").unwrap_err();
        assert!(why.contains("No API account was used"), "{why}");
    }
}
