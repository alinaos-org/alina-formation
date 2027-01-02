//! Every address the page uses, and who may use it. The page itself holds no
//! data. Everything else needs a paired device, and a change needs one that
//! may make changes.
use crate::{
    Res,
    acts::{self, Act},
    board,
    http::{Answer, Request, refusal},
    push,
    store::{self, Device, Push, now},
    watch::{Watch, deliver},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    sync::{Arc, Condvar, Mutex, PoisonError},
    time::Duration,
};

/// The prefix makes a browser refuse it from anywhere but this exact place.
const COOKIE: &str = "__Host-formation";
const YEAR: i64 = 365 * 86_400;

/// What came of a confirmed request, by the name its page gave it. A page
/// that lost the answer asks again and is told, and nothing happens twice.
type Once = VecDeque<(String, Option<Result<String, String>>)>;

pub struct Api {
    pub watch: Arc<Watch>,
    pub port: u16,
    once: Mutex<Once>,
    bell: Condvar,
}

struct File(&'static str, &'static str, &'static [u8]);

const FILES: &[File] = &[
    File(
        "/",
        "text/html; charset=utf-8",
        include_bytes!("../page/index.html"),
    ),
    File(
        "/app.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../page/app.js"),
    ),
    File(
        "/style.css",
        "text/css; charset=utf-8",
        include_bytes!("../page/style.css"),
    ),
    File(
        "/worker.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../page/worker.js"),
    ),
    File(
        "/manifest.json",
        "application/manifest+json",
        include_bytes!("../page/manifest.json"),
    ),
    File(
        "/icon-180.png",
        "image/png",
        include_bytes!("../page/icon-180.png"),
    ),
    File(
        "/icon-512.png",
        "image/png",
        include_bytes!("../page/icon-512.png"),
    ),
];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Pairing {
    code: String,
    #[serde(default)]
    name: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Confirmed {
    once: String,
    act: Act,
}

fn good(value: &Value) -> Answer {
    Answer {
        status: 200,
        kind: "application/json",
        body: value.to_string().into(),
        headers: vec![("Cache-Control", "no-store".into())],
    }
}

fn cookie(value: &str, age: i64) -> (&'static str, String) {
    (
        "Set-Cookie",
        format!("{COOKIE}={value}; Path=/; Max-Age={age}; Secure; HttpOnly; SameSite=Strict"),
    )
}

/// The computer's own name, so an owner of several knows which one this is.
fn computer() -> String {
    std::fs::read_to_string("/proc/sys/kernel/hostname")
        .unwrap_or_default()
        .trim()
        .into()
}

fn body<T: serde::de::DeserializeOwned>(request: &Request) -> Result<T, Answer> {
    serde_json::from_slice(&request.body)
        .map_err(|_| refusal(400, "This request is not understood. Load the page again."))
}

impl Api {
    pub fn new(port: u16) -> Self {
        Self {
            watch: Arc::default(),
            port,
            once: Mutex::default(),
            bell: Condvar::new(),
        }
    }

    /// Whether the request names a place its owner uses. A page elsewhere
    /// that points its own name at this computer gets nothing.
    fn place(&self, request: &Request) -> Res<Option<String>> {
        let host = request
            .header("host")
            .unwrap_or_default()
            .to_ascii_lowercase();
        let near = ["localhost", "127.0.0.1", "[::1]"]
            .iter()
            .any(|h| host == format!("{h}:{}", self.port));
        if near {
            return Ok(Some(format!("http://{host}")));
        }
        let address = store::read()?.address;
        Ok((!address.is_empty() && address == format!("https://{host}")).then_some(address))
    }

    fn device(request: &Request) -> Res<Option<Device>> {
        let wanted = format!("{COOKIE}=");
        let found = request
            .header("cookie")
            .into_iter()
            .flat_map(|c| c.split(';'))
            .find_map(|c| c.trim().strip_prefix(&wanted)?.split_once('.'));
        let Some((id, secret)) = found else {
            return Ok(None);
        };
        let Some(device) = store::read()?.device(id, secret).cloned() else {
            return Ok(None);
        };
        if device.seen + 3600 < now() {
            store::change(|s| {
                for d in s.devices.iter_mut().filter(|d| d.id == device.id) {
                    d.seen = now();
                }
                Ok(())
            })?;
        }
        Ok(Some(device))
    }

    pub fn answer(&self, request: &Request) -> Answer {
        // Tailscale marks what comes from the open internet. None of it is
        // ever for this page, whatever somebody opened by mistake.
        if request.has("tailscale-funnel-request") {
            return refusal(403, "This page is not for the open internet.");
        }
        let origin = match self.place(request) {
            Ok(Some(origin)) => origin,
            Ok(None) => return refusal(403, "This address is not one Formation knows."),
            Err(why) => return refusal(503, &why),
        };
        let reading = matches!(request.method.as_str(), "GET" | "HEAD");
        if let Some(File(_, kind, bytes)) = FILES.iter().find(|f| f.0 == request.path) {
            if !reading {
                return refusal(405, "This is only to be read.");
            }
            return Answer {
                status: 200,
                kind,
                body: bytes.to_vec(),
                headers: vec![("Cache-Control", "no-cache".into())],
            };
        }
        if !reading {
            // A form or a page from elsewhere cannot send both of these.
            let own = request.header("origin") == Some(&origin);
            let kind = request.header("content-type") == Some("application/json");
            if request.method != "POST" || !own || !kind {
                return refusal(403, "This did not come from Formation's own page.");
            }
        }
        if !reading && request.path == "/api/pair" {
            return self.pair(request);
        }
        let device = match Self::device(request) {
            Ok(Some(device)) => device,
            Ok(None) => return refusal(401, "This device is not paired."),
            Err(why) => return refusal(503, &why),
        };
        let done = if reading {
            self.read(request, &device)
        } else {
            self.write(request, &device)
        };
        done.unwrap_or_else(|a| a)
    }

    fn pair(&self, request: &Request) -> Answer {
        let asked: Pairing = match body(request) {
            Ok(asked) => asked,
            Err(answer) => return answer,
        };
        match store::change(|s| s.pair(&asked.code, &asked.name)) {
            Ok(Some((id, secret))) => {
                let mut answer = good(&json!({"paired": true}));
                answer.headers.push(cookie(&format!("{id}.{secret}"), YEAR));
                answer
            }
            Ok(None) => refusal(
                403,
                "That code is wrong, used or too old. Run 'formation phone pair' on the computer for a new one.",
            ),
            Err(why) => refusal(503, &why),
        }
    }

    fn read(&self, request: &Request, device: &Device) -> Result<Answer, Answer> {
        let failed = |why: String| refusal(503, &why);
        let run = request.word("run");
        Ok(match request.path.as_str() {
            "/api/me" => good(&json!({
                "computer": computer(),
                "version": env!("CARGO_PKG_VERSION"),
                "name": device.name,
                "read_only": device.read_only,
                "alerts": device.push.as_ref().map(|p| json!({"endpoint": p.endpoint, "names": p.names})),
                "key": push::public_key().map_err(failed)?,
            })),
            "/api/board" => {
                let after = request.word("after").parse().unwrap_or(0);
                let wait = Duration::from_secs(if after == 0 { 0 } else { 25 });
                let (version, view) = self.watch.view(after, wait).map_err(failed)?;
                // It may have been forgotten while this waited.
                if Self::device(request).map_err(failed)?.is_none() {
                    return Err(refusal(401, "This device is not paired."));
                }
                good(&json!({"version": version, "board": *view}))
            }
            "/api/run" => {
                let mut page = board::page(run, "", self.watch.late(run)).map_err(failed)?;
                page["name"] = self
                    .watch
                    .name(page["run"]["project"].as_i64().unwrap_or_default())
                    .into();
                good(&page)
            }
            "/api/evidence" => good(&board::evidence(run).map_err(failed)?),
            "/api/picture" => Answer {
                status: 200,
                kind: "image/png",
                body: board::picture(run, request.word("sha")).map_err(failed)?,
                headers: vec![("Cache-Control", "no-store".into())],
            },
            _ => refusal(404, "There is nothing here."),
        })
    }

    fn write(&self, request: &Request, device: &Device) -> Result<Answer, Answer> {
        let failed = |why: String| refusal(503, &why);
        let mine = |how: &dyn Fn(&mut Device)| {
            store::change(|s| {
                s.devices
                    .iter_mut()
                    .filter(|d| d.id == device.id)
                    .for_each(how);
                Ok(())
            })
        };
        Ok(match request.path.as_str() {
            "/api/act" => {
                if device.read_only {
                    return Err(refusal(403, "This device was paired only to look."));
                }
                let asked: Confirmed = body(request)?;
                let plain = |b: u8| b.is_ascii_alphanumeric() || b == b'-';
                if !(16..=64).contains(&asked.once.len()) || !asked.once.bytes().all(plain) {
                    return Err(refusal(400, "This request has no name."));
                }
                let name = format!("{} {}", device.id, asked.once);
                let done = self.once(&name, || acts::act(asked.act, &self.watch));
                self.watch.nudge();
                match done {
                    Ok(say) => good(&json!({"say": say})),
                    Err(why) => refusal(409, &why),
                }
            }
            "/api/attach" => {
                if device.read_only {
                    return Err(refusal(403, "This device was paired only to look."));
                }
                match acts::attach(body(request)?) {
                    Ok(files) => good(&json!({"files": files})),
                    Err(why) => refusal(409, &why),
                }
            }
            "/api/alerts" => {
                let wanted: Option<Push> = body(request)?;
                if wanted.as_ref().is_some_and(|p| !push::valid(p)) {
                    return Err(refusal(
                        400,
                        "This browser's push service is not one Formation knows.",
                    ));
                }
                mine(&|d| d.push.clone_from(&wanted)).map_err(failed)?;
                good(&json!({"alerts": wanted.is_some()}))
            }
            "/api/alerts/test" => {
                let push = device
                    .push
                    .as_ref()
                    .ok_or_else(|| refusal(409, "Alerts are off on this device."))?;
                let text = json!({"title": "Formation", "body": "Alerts reach this device.",
                    "tag": "test", "open": "/"});
                match deliver(&device.id, push, &text, true).map_err(failed)? {
                    push::Sent::Yes => good(&json!({"say": "Sent. It should arrive in a moment."})),
                    push::Sent::Gone => refusal(
                        409,
                        "This browser took its alerts back. Turn them on again.",
                    ),
                    push::Sent::Not => {
                        refusal(503, "The push service did not take it. Try again later.")
                    }
                }
            }
            "/api/forget" => {
                store::change(|s| {
                    s.devices.retain(|d| d.id != device.id);
                    Ok(())
                })
                .map_err(failed)?;
                let mut answer = good(&json!({"forgotten": true}));
                answer.headers.push(cookie("", 0));
                answer
            }
            _ => refusal(404, "There is nothing here."),
        })
    }

    /// Do something once for each name. The second asker waits for the first
    /// and hears the same.
    fn once(&self, name: &str, act: impl FnOnce() -> Res<String>) -> Res<String> {
        let mut all = self.once.lock().unwrap_or_else(PoisonError::into_inner);
        loop {
            match all.iter().find(|(n, _)| n == name) {
                Some((_, Some(done))) => return done.clone(),
                Some((_, None)) => {
                    all = self.bell.wait(all).unwrap_or_else(PoisonError::into_inner);
                }
                None => break,
            }
        }
        if all.len() >= 256 {
            all.pop_front();
        }
        all.push_back((name.into(), None));
        drop(all);
        let done = act();
        let mut all = self.once.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(entry) = all.iter_mut().find(|(n, _)| n == name) {
            entry.1 = Some(done.clone());
        }
        self.bell.notify_all();
        done
    }
}
