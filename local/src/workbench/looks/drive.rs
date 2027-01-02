//! Drives a browser that runs inside the sandbox.
//!
//! The browser speaks its debugging protocol over two named pipes that only
//! this computer's side can open, so nothing listens on a port. What comes
//! back was produced beside the project's own code. Sizes are bounded, and
//! every answer is read as data.
use super::{MAX_PICTURE, MAX_PICTURES, PAGE, STEADY};
use crate::{bench::*, snapshot};
use base64::Engine;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashSet},
    fs::File,
    io::{self, Read, Write},
    os::fd::AsRawFd,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

/// The longest single message, which is a picture in base64.
const MESSAGE: usize = MAX_PICTURE * 4 / 3 + 64 * 1024;
/// How long the project's server may take to answer at all.
const READY: Duration = Duration::from_secs(90);
/// How long a page may take to load, and a step to find what it needs.
const LOAD: Duration = Duration::from_secs(30);
const STEP: Duration = Duration::from_secs(10);
/// How long a page may keep changing before it counts as never standing still.
const SETTLE: Duration = Duration::from_secs(6);
/// The tallest picture, for a page that scrolls.
const TALL: u32 = 5000;
const ERRORS: usize = 8;

/// Why no more can be learned from this browser.
pub(super) struct Lost(pub String);

/// What was found.
#[derive(Default)]
pub(in super::super) struct Looked {
    pub shots: Vec<Shot>,
    pub pictures: BTreeMap<String, Vec<u8>>,
    /// Set when the browser could not be driven. Then there is no result.
    pub lost: Option<String>,
}

pub(super) struct Browser<'a> {
    ask: File,
    say: File,
    buffer: Vec<u8>,
    next: u64,
    stop: &'a AtomicBool,
    /// What the open page did since it was opened.
    session: String,
    frame: String,
    loaded: bool,
    status: Option<i64>,
    open: HashSet<String>,
    spoke: Instant,
    errors: Vec<String>,
}

fn wait(fd: i32, events: i16, within: Duration) -> io::Result<i16> {
    let mut poll = libc::pollfd {
        fd,
        events,
        revents: 0,
    };
    // SAFETY: one valid descriptor record for the length of the call.
    let n = unsafe { libc::poll(&mut poll, 1, within.as_millis().min(200) as i32) };
    if n < 0 {
        let e = io::Error::last_os_error();
        return if e.kind() == io::ErrorKind::Interrupted {
            Ok(0)
        } else {
            Err(e)
        };
    }
    Ok(poll.revents)
}

fn gone() -> Lost {
    Lost("The browser ended before it showed every page, so there is no result.".into())
}

fn text(value: &Value, at: &str) -> String {
    value
        .pointer(at)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

impl<'a> Browser<'a> {
    /// Both files are non-blocking ends of named pipes.
    pub fn new(ask: File, say: File, stop: &'a AtomicBool) -> Self {
        Self {
            ask,
            say,
            buffer: vec![],
            next: 0,
            stop,
            session: String::new(),
            frame: String::new(),
            loaded: false,
            status: None,
            open: HashSet::new(),
            spoke: Instant::now(),
            errors: vec![],
        }
    }

    fn write(&mut self, text: &[u8]) -> Result<(), Lost> {
        let deadline = Instant::now() + STEP;
        let mut rest = text;
        while !rest.is_empty() {
            match self.ask.write(rest) {
                Ok(n) => rest = &rest[n..],
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                    if Instant::now() > deadline || self.stop.load(Ordering::Relaxed) {
                        return Err(gone());
                    }
                    wait(self.ask.as_raw_fd(), libc::POLLOUT, STEP).map_err(|_| gone())?;
                }
                Err(_) => return Err(gone()),
            }
        }
        Ok(())
    }

    /// The next message, or nothing when the time is up.
    fn read(&mut self, deadline: Instant) -> Result<Option<Value>, Lost> {
        let mut from = 0;
        loop {
            if let Some(end) = self.buffer[from..].iter().position(|b| *b == 0) {
                let rest = self.buffer.split_off(from + end + 1);
                let message = std::mem::replace(&mut self.buffer, rest);
                return serde_json::from_slice(&message[..message.len() - 1])
                    .map(Some)
                    .map_err(|_| gone());
            }
            from = self.buffer.len();
            if from > MESSAGE {
                return Err(Lost(
                    "A page is too large to take a picture of, so there is no result.".into(),
                ));
            }
            if self.stop.load(Ordering::Relaxed) {
                return Err(gone());
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(None);
            }
            let ready = wait(self.say.as_raw_fd(), libc::POLLIN, left).map_err(|_| gone())?;
            if ready & libc::POLLIN != 0 {
                let mut chunk = [0u8; 64 * 1024];
                match self.say.read(&mut chunk) {
                    Ok(0) => return Err(gone()),
                    Ok(n) => self.buffer.extend_from_slice(&chunk[..n]),
                    Err(e)
                        if matches!(
                            e.kind(),
                            io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                        ) => {}
                    Err(_) => return Err(gone()),
                }
            } else if ready & (libc::POLLHUP | libc::POLLERR | libc::POLLNVAL) != 0 {
                return Err(gone());
            }
        }
    }

    fn error(&mut self, text: &str) {
        let line = super::plain(text, 200);
        if !line.is_empty() && self.errors.len() < ERRORS && !self.errors.contains(&line) {
            self.errors.push(line);
        }
    }

    /// Something the browser said on its own.
    fn heard(&mut self, message: &Value) -> Result<(), Lost> {
        let method = text(message, "/method");
        if text(message, "/sessionId") != self.session {
            return Ok(());
        }
        let params = &message["params"];
        match method.as_str() {
            "Page.loadEventFired" => self.loaded = true,
            "Page.javascriptDialogOpening" => {
                self.send("Page.handleJavaScriptDialog", json!({"accept": true}))?;
            }
            "Network.requestWillBeSent" => {
                // A stream for live reloading never ends.
                if params["type"] != "EventSource" && self.open.len() < 4096 {
                    self.open.insert(text(params, "/requestId"));
                }
                self.spoke = Instant::now();
            }
            "Network.loadingFinished" | "Network.loadingFailed" => {
                self.open.remove(&text(params, "/requestId"));
                self.spoke = Instant::now();
            }
            "Network.responseReceived"
                if params["type"] == "Document" && params["frameId"] == *self.frame =>
            {
                self.status = params.pointer("/response/status").and_then(Value::as_i64);
            }
            "Runtime.exceptionThrown" => {
                let what = text(params, "/exceptionDetails/exception/description");
                let what = if what.is_empty() {
                    text(params, "/exceptionDetails/text")
                } else {
                    what
                };
                self.error(what.lines().next().unwrap_or_default());
            }
            "Runtime.consoleAPICalled" if params["type"] == "error" => {
                let words: Vec<String> = params["args"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|a| match &a["value"] {
                        Value::Null => text(a, "/description"),
                        Value::String(s) => s.clone(),
                        other => other.to_string(),
                    })
                    .collect();
                self.error(&words.join(" "));
            }
            _ => {}
        }
        Ok(())
    }

    fn send(&mut self, method: &str, params: Value) -> Result<u64, Lost> {
        self.next += 1;
        let mut message = json!({"id": self.next, "method": method, "params": params});
        if !self.session.is_empty() {
            message["sessionId"] = self.session.clone().into();
        }
        let mut line = message.to_string().into_bytes();
        line.push(0);
        self.write(&line)?;
        Ok(self.next)
    }

    /// Ask, and wait for the answer. An inner error is the browser's refusal.
    fn call(
        &mut self,
        method: &str,
        params: Value,
        within: Duration,
    ) -> Result<Result<Value, String>, Lost> {
        let id = self.send(method, params)?;
        let deadline = Instant::now() + within;
        while let Some(mut message) = self.read(deadline)? {
            if message["id"] == id {
                return Ok(match message.get("error") {
                    Some(e) => Err(super::plain(&text(e, "/message"), 200)),
                    None => Ok(message["result"].take()),
                });
            }
            self.heard(&message)?;
        }
        Err(Lost(
            "The browser stopped answering, so there is no result.".into(),
        ))
    }

    fn must(&mut self, method: &str, params: Value) -> Result<Value, Lost> {
        self.call(method, params, LOAD)?
            .map_err(|e| Lost(format!("The browser refused to work: {e}")))
    }

    /// Listen for a while.
    fn pause(&mut self, span: Duration) -> Result<(), Lost> {
        let until = Instant::now() + span;
        while let Some(message) = self.read(until)? {
            self.heard(&message)?;
        }
        Ok(())
    }

    /// Ask the page something from a world its own scripts cannot reach.
    /// Nothing comes back while it is on its way to another page.
    fn page(&mut self, what: &str) -> Result<Value, Lost> {
        let world = self.call(
            "Page.createIsolatedWorld",
            json!({"frameId": self.frame, "worldName": "formation"}),
            STEP,
        )?;
        let Some(context) = world.ok().and_then(|w| w["executionContextId"].as_i64()) else {
            return Ok(Value::Null);
        };
        let got = self.call(
            "Runtime.evaluate",
            json!({
                "expression": format!("({}).{what}", PAGE.trim_end().trim_end_matches(';')),
                "contextId": context,
                "returnByValue": true,
            }),
            STEP,
        )?;
        Ok(got.map_or(Value::Null, |mut g| g["result"]["value"].take()))
    }

    /// A page of its own, with nothing left from the one before.
    fn start(&mut self, size: Size) -> Result<String, Lost> {
        self.session.clear();
        let context = text(
            &self.must(
                "Target.createBrowserContext",
                json!({"disposeOnDetach": false}),
            )?,
            "/browserContextId",
        );
        let target = self.must(
            "Target.createTarget",
            json!({"url": "about:blank", "browserContextId": context}),
        )?;
        let session = self.must(
            "Target.attachToTarget",
            json!({"targetId": target["targetId"], "flatten": true}),
        )?;
        self.session = text(&session, "/sessionId");
        self.errors.clear();
        (self.loaded, self.status) = (false, None);
        self.open.clear();
        for (method, params) in [
            ("Page.enable", json!({})),
            ("Runtime.enable", json!({})),
            ("Network.enable", json!({})),
            (
                "Emulation.setDeviceMetricsOverride",
                // A narrow window and not a phone, which would draw a page that
                // names no width on a much wider sheet.
                json!({"width": size.width, "height": size.height, "deviceScaleFactor": 1,
                    "mobile": false}),
            ),
            (
                "Emulation.setEmulatedMedia",
                json!({"features": [
                    {"name": "prefers-reduced-motion", "value": "reduce"},
                    {"name": "prefers-color-scheme", "value": "light"},
                ]}),
            ),
            (
                "Emulation.setTimezoneOverride",
                json!({"timezoneId": "UTC"}),
            ),
            (
                "Emulation.setFocusEmulationEnabled",
                json!({"enabled": true}),
            ),
            (
                "Page.addScriptToEvaluateOnNewDocument",
                json!({"source": STEADY}),
            ),
        ] {
            self.must(method, params)?;
        }
        let tree = self.must("Page.getFrameTree", json!({}))?;
        self.frame = text(&tree, "/frameTree/frame/id");
        Ok(context)
    }

    /// Open an address. The reason it did not open is the page's own fault.
    fn open(&mut self, address: &str) -> Result<Result<(), String>, Lost> {
        (self.loaded, self.status) = (false, None);
        self.open.clear();
        let went = self.call("Page.navigate", json!({"url": address}), LOAD)?;
        let why = match &went {
            Ok(went) => text(went, "/errorText"),
            Err(e) => e.clone(),
        };
        if !why.is_empty() {
            return Ok(Err(why));
        }
        let deadline = Instant::now() + LOAD;
        while !self.loaded {
            let Some(message) = self.read(deadline)? else {
                return Ok(Err(format!(
                    "the page did not finish loading in {} seconds",
                    LOAD.as_secs()
                )));
            };
            self.heard(&message)?;
        }
        Ok(match self.status {
            Some(code) if code >= 400 => Err(format!("the page answered {code}")),
            _ => Ok(()),
        })
    }

    /// Wait until nothing has been on its way for a moment.
    fn quiet(&mut self) -> Result<(), Lost> {
        let deadline = Instant::now() + SETTLE;
        while Instant::now() < deadline {
            // One slow answer does not hold up the picture for long.
            let enough = if self.open.is_empty() { 250 } else { 2000 };
            if self.spoke.elapsed() >= Duration::from_millis(enough) {
                break;
            }
            self.pause(Duration::from_millis(50))?;
        }
        Ok(())
    }

    /// Do one step. An inner error says why the page did not allow it.
    fn step(&mut self, step: &Do) -> Result<Result<(), String>, Lost> {
        let deadline = Instant::now() + STEP;
        let quoted = |t: &str| Value::from(t).to_string();
        loop {
            let done = match step {
                Do::Click { on } => {
                    let at = self.page(&format!("point({})", quoted(on)))?;
                    match (at["x"].as_f64(), at["y"].as_f64()) {
                        (Some(x), Some(y)) => {
                            for (kind, count) in
                                [("mouseMoved", 0), ("mousePressed", 1), ("mouseReleased", 1)]
                            {
                                let button = if count == 0 { "none" } else { "left" };
                                let _ = self.call(
                                    "Input.dispatchMouseEvent",
                                    json!({"type": kind, "x": x, "y": y, "button": button,
                                        "clickCount": count}),
                                    STEP,
                                )?;
                            }
                            true
                        }
                        _ => false,
                    }
                }
                Do::Fill { on, text } => {
                    let did = self.page(&format!("fill({},{})", quoted(on), quoted(text)))?;
                    match did.as_str() {
                        Some("type") => {
                            let _ = self.call("Input.insertText", json!({"text": text}), STEP)?;
                            true
                        }
                        Some("done") => true,
                        Some("unfit") => return Ok(Err(format!("{on} cannot be filled in"))),
                        _ => false,
                    }
                }
                Do::Press { key } => {
                    let (name, code, number, text) = match key.as_str() {
                        "Space" => (" ", "Space", 32, " "),
                        "Enter" => ("Enter", "Enter", 13, "\r"),
                        "Tab" => ("Tab", "Tab", 9, ""),
                        "Escape" => ("Escape", "Escape", 27, ""),
                        "Backspace" => ("Backspace", "Backspace", 8, ""),
                        "Delete" => ("Delete", "Delete", 46, ""),
                        "ArrowLeft" => ("ArrowLeft", "ArrowLeft", 37, ""),
                        "ArrowUp" => ("ArrowUp", "ArrowUp", 38, ""),
                        "ArrowRight" => ("ArrowRight", "ArrowRight", 39, ""),
                        _ => ("ArrowDown", "ArrowDown", 40, ""),
                    };
                    for kind in ["keyDown", "keyUp"] {
                        let mut event = json!({"type": kind, "key": name, "code": code,
                            "windowsVirtualKeyCode": number});
                        if kind == "keyDown" && !text.is_empty() {
                            event["text"] = text.into();
                        }
                        let _ = self.call("Input.dispatchKeyEvent", event, STEP)?;
                    }
                    true
                }
                Do::See { text } => {
                    self.page(&format!("sees({})", quoted(text)))? == Value::Bool(true)
                }
                Do::Gone { text } => {
                    self.page(&format!("sees({})", quoted(text)))? == Value::Bool(false)
                }
            };
            if done {
                if !matches!(step, Do::See { .. } | Do::Gone { .. }) {
                    self.pause(Duration::from_millis(100))?;
                    self.quiet()?;
                }
                return Ok(Ok(()));
            }
            if Instant::now() > deadline {
                return Ok(Err(match step {
                    Do::See { text } => format!("the words “{text}” are not on the page"),
                    Do::Gone { text } => format!("the words “{text}” are still on the page"),
                    Do::Click { on } | Do::Fill { on, .. } => {
                        format!(
                            "there is no visible “{on}” to {}",
                            match step {
                                Do::Click { .. } => "click",
                                _ => "fill in",
                            }
                        )
                    }
                    Do::Press { key } => format!("{key} could not be pressed"),
                }));
            }
            self.pause(Duration::from_millis(150))?;
        }
    }

    fn picture(&mut self, size: Size) -> Result<(Vec<u8>, bool), Lost> {
        let extent = self.page("extent()")?;
        let high = extent["height"].as_f64().unwrap_or(0.0) as u32;
        let wide = extent["width"].as_f64().unwrap_or(0.0) as u32 > size.width + 1;
        let high = high.clamp(size.height, TALL.max(size.height));
        let taken = self.call(
            "Page.captureScreenshot",
            json!({"format": "png", "captureBeyondViewport": true,
                "clip": {"x": 0, "y": 0, "width": size.width, "height": high, "scale": 1}}),
            LOAD,
        )?;
        let data = taken.map(|t| text(&t, "/data")).unwrap_or_default();
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(data)
            .unwrap_or_default();
        Ok((bytes, wide))
    }

    /// The page once it stands still: what is on it, and its picture.
    fn shoot(&mut self, size: Size, shot: &mut Shot) -> Result<Vec<u8>, Lost> {
        self.quiet()?;
        let begun = Instant::now();
        let mut last: Vec<u8> = vec![];
        let bytes = loop {
            let ready = self.page("still()")? == Value::Bool(true);
            let (bytes, wide) = self.picture(size)?;
            shot.wide = wide;
            if ready && !bytes.is_empty() && bytes == last {
                break bytes;
            }
            if begun.elapsed() > SETTLE {
                shot.moving = !bytes.is_empty();
                break bytes;
            }
            last = bytes;
            self.pause(Duration::from_millis(150))?;
        };
        let found = self.page("look()")?;
        shot.title = super::plain(&text(&found, "/title"), 120);
        shot.seen = super::tidy(serde_json::from_value(found["seen"].clone()).unwrap_or_default());
        Ok(bytes)
    }
}

/// Open every page at every size. `ended` says that the project's server is
/// no longer running.
pub(in super::super) fn drive(
    look: &Look,
    ask: File,
    say: File,
    stop: &AtomicBool,
    ended: PathBuf,
) -> Looked {
    let mut found = Looked::default();
    let mut browser = Browser::new(ask, say, stop);
    if let Err(Lost(why)) = every(look, &mut browser, &ended, &mut found) {
        found.lost = Some(why);
    }
    found
}

fn every(look: &Look, browser: &mut Browser, ended: &Path, found: &mut Looked) -> Result<(), Lost> {
    browser
        .call("Browser.getVersion", json!({}), LOAD)?
        .map_err(Lost)?;
    let begun = Instant::now();
    let (mut answered, mut kept) = (false, 0);
    for page in &look.pages {
        for size in &look.sizes {
            let mut shot = Shot {
                page: page.name.clone(),
                width: size.width,
                height: size.height,
                ..Default::default()
            };
            let context = browser.start(*size)?;
            let address = format!("http://localhost:{}{}", look.port, page.path);
            let opened = loop {
                let went = browser.open(&address)?;
                match went {
                    Err(why) if !answered && why.contains("ERR_CONNECTION_REFUSED") => {
                        let over = ended.symlink_metadata().is_ok();
                        if over || begun.elapsed() > READY {
                            break Err(if over {
                                "the project's server ended before it answered".to_owned()
                            } else {
                                format!(
                                    "the project's server did not answer on port {} in {} seconds",
                                    look.port,
                                    READY.as_secs()
                                )
                            });
                        }
                        browser.pause(Duration::from_millis(200))?;
                    }
                    other => {
                        answered = true;
                        break other;
                    }
                }
            };
            if let Err(why) = opened {
                shot.fault = super::plain(&why, 300);
            }
            if shot.fault.is_empty() {
                browser.quiet()?;
                for (i, step) in page.steps.iter().enumerate() {
                    if let Err(why) = browser.step(step)? {
                        let why = format!("step {}, {}, failed: {why}", i + 1, step.said());
                        shot.fault = super::plain(&why, 300);
                        break;
                    }
                }
            }
            if answered {
                // Also where it went wrong, because that picture says most.
                let bytes = browser.shoot(*size, &mut shot)?;
                shot.errors = std::mem::take(&mut browser.errors);
                if !bytes.is_empty()
                    && bytes.len() <= MAX_PICTURE
                    && kept + bytes.len() <= MAX_PICTURES
                {
                    kept += bytes.len();
                    shot.sha256 = snapshot::hash(&bytes);
                    found.pictures.insert(shot.sha256.clone(), bytes);
                } else if shot.fault.is_empty() {
                    shot.fault = "no picture could be taken, or it is too large to keep".into();
                }
            }
            found.shots.push(shot);
            browser.session.clear();
            let _ = browser.call(
                "Target.disposeBrowserContext",
                json!({"browserContextId": context}),
                STEP,
            )?;
            if !answered {
                // The other pages would only wait as long again.
                return Ok(());
            }
        }
    }
    Ok(())
}
