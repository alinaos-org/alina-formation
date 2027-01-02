//! One operator-initiated question. Native clients own authentication and network
//! traffic. Only text and a model label cross the worker's event boundary.
pub(crate) mod talk;

use crate::{
    Result, Store, Update, budget,
    ollama::{self, Ollama, Stats},
    protocol::{Event, Model, Origin, PlanStatus, Window},
    store::auto_title,
};
use rusqlite::params;
use serde_json::{Value, json};
use std::{
    env, fs,
    io::{BufRead, BufReader, Read, Write},
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender},
    },
    time::{Duration, Instant},
};

pub(crate) mod grok;

pub struct Route {
    pub(crate) origin: Origin,
    pub(crate) name: String,
    pub(crate) prompt: String,
}

pub fn ask(
    db: &mut Store,
    project: i64,
    model: Option<Model>,
    prompt: String,
    [codex, claude]: [bool; 2],
    gemini: Option<String>,
    intent: &crate::store::Intent,
) -> Result<()> {
    let prompt = prompt.trim();
    if prompt.is_empty() || prompt.contains('\0') || prompt.starts_with('/') {
        return Err("Enter a plain text question, without a leading slash.".into());
    }
    let mut routes = vec![];
    let mut add = |origin, name: &str| {
        routes.push(Route {
            origin,
            name: name.into(),
            prompt: prompt.into(),
        })
    };
    if codex {
        add(Origin::Codex, "ChatGPT default");
    }
    if claude {
        add(Origin::ClaudeCode, "Claude Code default");
    }
    if let Some(name) = gemini {
        if !crate::protocol::GEMINI_MODELS.contains(&name.as_str()) {
            return Err("Select a supported Gemini model".into());
        }
        add(Origin::Gemini, &name);
    }
    if routes.is_empty() {
        return Err("Select at least one native client".into());
    }
    if prompt.len() > 6144 {
        return Err("Use a plain text question of at most 6,144 bytes.".into());
    }
    // Manual subscription pairs have no local payload or local budget event.
    // A missing or failed local model on a mixed request never selects this path.
    let mut requests = Vec::new();
    if let Some(local) = model {
        let messages = ollama::messages(vec![], prompt)?;
        let client = Ollama::loopback();
        let cost = client.verify(&local)?;
        budget::authorize_local(&mut db.db, project, &[cost])?;
        requests.push((0, local, client, messages));
    } else if routes.len() < 2 || intent.route.is_some() {
        return Err("Select at least two subscriptions for a manual comparison.".into());
    }
    let first_remote = requests.len();
    let (first_name, first_digest) = requests
        .first()
        .map(|(_, m, _, _)| (m.name.as_str(), m.digest.as_str()))
        .unwrap_or((routes[0].name.as_str(), ""));
    // Durable, immutable inputs precede every dispatch. A lost worker never
    // replays these turns, even if the remote outcome is unknown.
    let tx = db.db.transaction()?;
    let title = format!("Live · {}", auto_title(prompt));
    tx.execute(
        "INSERT INTO threads(project,title,model,digest) VALUES(?,?,?,?)",
        params![project, title, first_name, first_digest],
    )?;
    let thread = tx.last_insert_rowid();
    for (i, (origin, name, digest)) in requests
        .iter()
        .map(|(_, m, _, _)| (Origin::Ollama, &m.name, m.digest.as_str()))
        .chain(routes.iter().map(|r| (r.origin, &r.name, "")))
        .enumerate()
    {
        tx.execute(
            "INSERT INTO turns(thread,prompt,state) VALUES(?,?,'streaming')",
            params![thread, prompt],
        )?;
        let turn = tx.last_insert_rowid();
        crate::scores::stage(&tx, turn, intent.task, prompt, false)?;
        if i == 1
            && let Some(note) = intent.route
        {
            // Automatic subscription comparisons always have exactly one
            // remote choice in addition to the local reference.
            crate::route_notes::save(&tx, turn, note)?;
        }
        tx.execute(
            "INSERT INTO live_routes(thread,position,turn,origin,model,digest,series) VALUES(?,?,?,?,?,?,?1)",
            params![thread, i as i64, turn, origin.code(), name, digest],
        )?;
    }
    crate::native::stage(&tx, thread, intent)?;
    tx.commit()?;
    crate::stream(
        db,
        thread,
        requests,
        routes
            .into_iter()
            .enumerate()
            .map(|(i, r)| (i + first_remote, r))
            .collect(),
    )
}

// No inherited key, endpoint, agent socket, working tree or profile override.
fn launch(home: &Path, exe: &Path) -> Result<Command> {
    let path = env::var_os("PATH").ok_or("No client search path")?;
    let mut c = Command::new(crate::native::SETPRIV);
    c.args(["--pdeathsig", "KILL", "--"])
        .arg(exe)
        .current_dir("/")
        .env_clear()
        .env("HOME", home)
        .env(
            "PATH",
            env::join_paths(env::split_paths(&path).filter(|p| p.is_absolute()))?,
        )
        .env("LANG", "C.UTF-8")
        .stderr(Stdio::null())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped());
    Ok(c)
}

enum Output<'a> {
    Stream(&'a SyncSender<Update>),
    Review,
    /// A review's rules with nothing written to the caller's output. A
    /// development run reports in its own words.
    Quiet,
    /// A conversation in which the agent uses Formation's own tools. It can
    /// last an hour, and its words go to the ledger and not into one answer.
    Talk,
    /// The same admission, and then the client's own list of models in place
    /// of an answer. No prompt is sent and nothing is counted.
    List,
}

/// A picture that goes with a prompt, already cleaned.
#[derive(Clone, Default)]
pub(super) struct Picture {
    /// `image/png` or `image/jpeg`.
    pub media: String,
    /// Its bytes in base64.
    pub data: String,
}

struct Session<'a> {
    pictures: &'a [Picture],
    turn: Option<i64>,
    lane: usize,
    output: Output<'a>,
    stop: &'a AtomicBool,
    start: Instant,
    answer: String,
    timeout: Duration,
    tokens: (Option<i64>, Option<i64>),
    receipt: Receipt,
    /// The highest share of the plan's allowance reported so far, in percent.
    allowance: std::cell::Cell<Option<u8>>,
}

/// What a client reported about one request, kept whether or not the answer
/// was usable. Absent counts were not reported and are never guessed.
#[derive(Clone, Default)]
pub(super) struct Receipt {
    /// The prompt was admitted and counted. False means nothing left.
    pub sent: bool,
    /// The model the provider says answered.
    pub model: String,
    /// All input tokens, including any the provider served from a cache.
    pub input: Option<u64>,
    pub cached: Option<u64>,
    pub output: Option<u64>,
    /// How much of the plan's allowance the client said is used, in percent.
    pub allowance: Option<u8>,
    /// The plan had no room, so the provider answered nothing.
    pub refused: bool,
    /// When this client may be asked again without its owner, if the request
    /// never left or was refused for want of room in the plan.
    pub until: Option<i64>,
}
impl Session<'_> {
    /// Leave the client alone until its plan resets. What is returned says so.
    fn full(&mut self, origin: Origin, reset: Option<i64>, status: PlanStatus) -> Result<()> {
        let why = crate::native::pause(origin, reset)?;
        // Words that came before it were an answer, which is now lost.
        self.receipt.refused = self.answer.is_empty();
        // The status alone would be refused in more general words.
        let _ = self.plan(origin, status);
        Err(why.into())
    }
    fn admit(&mut self, origin: Origin) -> Result<()> {
        self.active()?;
        crate::native::admit(origin, self.turn)?;
        self.receipt.sent = true;
        self.active()
    }
    fn reserve(&self, origin: Origin, prompt: Option<&str>) -> Result<u8> {
        self.active()?;
        if prompt.is_none() && matches!(self.output, Output::Stream(_)) {
            return Ok(0);
        }
        crate::native::capacity(origin, 1)
    }
    fn active(&self) -> Result<()> {
        if self.stop.load(Ordering::Acquire) {
            return Err("Stopped".into());
        }
        if self.start.elapsed() > self.timeout {
            return Err("Client timeout. Remote usage unconfirmed.".into());
        }
        Ok(())
    }
    fn plan(&self, origin: Origin, status: PlanStatus) -> Result<()> {
        let used = match status {
            PlanStatus::Codex {
                primary, secondary, ..
            } => primary.max(secondary).and_then(|p| u8::try_from(p).ok()),
            PlanStatus::Claude { used, .. } => used,
            PlanStatus::Gemini {
                minimum_remaining, ..
            } => Some(100u8.saturating_sub(minimum_remaining)),
            PlanStatus::Unavailable | PlanStatus::GeminiCreditsBlocked => None,
        };
        self.allowance.set(self.allowance.get().max(used));
        match self.output {
            Output::Stream(tx) => tx.send(Update::Plan(self.lane, origin, status))?,
            Output::Review | Output::Quiet | Output::Talk | Output::List => {
                let allowed = matches!(
                    status,
                    PlanStatus::Codex {
                        included: Some(true),
                        ..
                    } | PlanStatus::Claude { limited: false, .. }
                        | PlanStatus::Gemini {
                            available: true,
                            ..
                        }
                );
                if matches!(self.output, Output::Review) {
                    crate::emit(Event::Plan { origin, status })?;
                }
                if !allowed {
                    return Err(
                        "Included usage unavailable or unknown. Check the selected subscription."
                            .into(),
                    );
                }
            }
        }
        Ok(())
    }
    fn identify(&mut self, name: &Value) -> Result<()> {
        let name = name
            .as_str()
            .filter(|s| {
                !s.is_empty()
                    && s.len() <= 96
                    && s.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"-_./:".contains(&b))
            })
            .ok_or("Invalid model label")?;
        self.receipt.model = name.into();
        if let Output::Stream(tx) = self.output {
            tx.send(Update::Model(self.lane, name.into()))?;
        }
        Ok(())
    }
    fn text(&mut self, s: &str) -> Result<()> {
        self.active()?;
        // A development run's reply can carry whole files. A chat cannot.
        let quiet = matches!(self.output, Output::Quiet);
        if self.answer.len() + s.len() > if quiet { 1024 * 1024 } else { 65536 } {
            return Err(if quiet {
                "Answer exceeded 1 MiB"
            } else {
                "Answer exceeded 64 KiB"
            }
            .into());
        }
        if !s.is_empty() {
            self.answer.push_str(s);
            if let Output::Stream(tx) = self.output {
                tx.send(Update::Text(self.lane, s.into()))?;
            }
        }
        Ok(())
    }
    fn finish(&mut self, final_text: &Value) -> Result<()> {
        let text = final_text
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .ok_or("Missing final answer")?;
        let suffix = text
            .strip_prefix(&self.answer)
            .ok_or("Final answer differs from streamed text")?;
        self.text(suffix)
    }
}

// The reader can block on a silent CLI. Its owner still polls cancellation,
// bounds the byte stream and reaps the process on every return path.
struct Client {
    child: Child,
    // A malformed line must not look like a clean end of a status report.
    lines: Receiver<Option<String>>,
}
impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
impl Client {
    fn open(cmd: &mut Command, s: &Session) -> Result<Self> {
        s.active()?;
        let mut child = cmd
            .spawn()
            .map_err(|_| "Install the native client and setpriv")?;
        let stdout = child.stdout.take().unwrap();
        let (tx, lines) = mpsc::sync_channel(12);
        let most = match s.output {
            Output::Talk => 1024 * 1024 * 1024,
            _ => 64 * 1024 * 1024,
        };
        std::thread::spawn(move || {
            for line in BufReader::new(stdout.take(most)).lines() {
                let Some(line) = line.ok().filter(|line| line.len() <= 4 * 1024 * 1024) else {
                    let _ = tx.send(None);
                    break;
                };
                if tx.send(Some(line)).is_err() {
                    break;
                }
            }
        });
        // Set flags after constructing the owner. On failure, Drop still
        // terminates and reaps our child. Only the parent's write end changes.
        let client = Self { child, lines };
        client.nonblocking_input()?;
        Ok(client)
    }

    fn nonblocking_input(&self) -> Result<()> {
        use std::os::fd::AsRawFd;
        let fd = self
            .child
            .stdin
            .as_ref()
            .ok_or("No native input pipe")?
            .as_raw_fd();
        // SAFETY: this borrowed descriptor stays open for both calls. F_GETFL
        // takes no argument, F_SETFL takes an integer. No pointer is passed.
        let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
        if flags < 0 || unsafe { libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) } < 0 {
            return Err("Cannot supervise native input".into());
        }
        Ok(())
    }

    fn write_input(&mut self, s: &Session, mut input: &[u8]) -> Result<()> {
        use std::io::ErrorKind;
        let pipe = self.child.stdin.as_mut().ok_or("Native input closed")?;
        while !input.is_empty() {
            s.active()?;
            match pipe.write(input) {
                Ok(0) => return Err("Native client stopped reading".into()),
                Ok(n) => input = &input[n..],
                Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                Err(e) if e.kind() == ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(10))
                }
                Err(_) => return Err("Native client input interrupted".into()),
            }
        }
        s.active()
    }

    fn send(&mut self, s: &Session, msg: Value) -> Result<()> {
        let mut line = serde_json::to_vec(&msg)?;
        line.push(b'\n');
        self.write_input(s, &line)
    }
    fn next(&self, s: &Session) -> Result<Value> {
        loop {
            s.active()?;
            match self.lines.recv_timeout(Duration::from_millis(100)) {
                Ok(Some(line)) => {
                    return serde_json::from_str(&line).map_err(|_| "Invalid native stream".into());
                }
                Ok(None) => return Err("Invalid native stream".into()),
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(_) => return Err("Client disconnected. Check login, quota and network.".into()),
            }
        }
    }
    // A one-shot check must return exactly one nonempty report and exit cleanly.
    // Drain stdout while waiting so a second report cannot fill the pipe.
    fn status_line(mut self, s: &Session) -> Result<String> {
        drop(self.child.stdin.take());
        let mut result = None;
        loop {
            s.active()?;
            match self.lines.recv_timeout(Duration::from_millis(100)) {
                Ok(Some(line)) if line.trim().is_empty() => {}
                Ok(Some(line)) if result.is_none() => result = Some(line),
                Ok(_) => return Err("Ambiguous or unreadable native status.".into()),
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
        }
        loop {
            s.active()?;
            if let Some(exit) = self.child.try_wait()? {
                if !exit.success() {
                    return Err("Native status check failed.".into());
                }
                return result.ok_or_else(|| "Missing native status.".into());
            }
            std::thread::sleep(Duration::from_millis(15));
        }
    }
    fn rpc(&mut self, s: &Session, id: u8, method: &str, params: Value) -> Result<Value> {
        self.send(s, json!({"id":id,"method":method,"params":params}))?;
        loop {
            let msg = self.next(s)?;
            if msg.get("id").is_none() {
                if (id == 4 && msg["method"] == "account/rateLimits/updated")
                    || ((3..=4).contains(&id) && msg["method"] == "account/updated")
                {
                    return Err(
                        "Codex account or quota changed. Check usage again. No prompt sent.".into(),
                    );
                }
                continue;
            }
            if msg["id"] != id || msg.get("method").is_some() || msg.get("error").is_some() {
                return Err("Codex declined the request. Check sign-in and quota.".into());
            }
            return Ok(msg["result"].clone());
        }
    }
}

impl Route {
    pub fn run(
        self,
        lane: usize,
        turn: i64,
        tx: &SyncSender<Update>,
        stop: &AtomicBool,
    ) -> Result<Stats> {
        let mut s = Session {
            pictures: &[],
            turn: Some(turn),
            timeout: Duration::from_secs(180),
            tokens: (None, None),
            receipt: Receipt::default(),
            allowance: Default::default(),
            lane,
            output: Output::Stream(tx),
            stop,
            start: Instant::now(),
            answer: String::new(),
        };
        match self.origin {
            Origin::Codex => codex(&mut s, Some(&self.prompt), &self.name)?,
            Origin::ClaudeCode => claude(&mut s, Some(&self.prompt), &self.name)?,
            Origin::Gemini => gemini(&mut s, Some(&self.prompt), &self.name)?,
            _ => return Err("Unsupported live provider".into()),
        }
        Ok(Stats {
            capped: false,
            input: s.tokens.0,
            output: s.tokens.1,
            duration: Some(s.start.elapsed().as_nanos() as i64),
        })
    }
}

// Buffer structured output privately until the worker checks all four quotations.
pub(super) fn review(
    origin: Origin,
    model: &str,
    prompt: &str,
    stop: &AtomicBool,
) -> Result<String> {
    review_request(origin, model, Some(prompt), stop)
}

pub(super) fn review_request(
    origin: Origin,
    model: &str,
    prompt: Option<&str>,
    stop: &AtomicBool,
) -> Result<String> {
    turn(
        origin,
        model,
        prompt,
        stop,
        Duration::from_secs(180),
        Output::Review,
    )
}

/// One reply for a development run: the same clients, admission and
/// isolation as a review, with time to write a whole change. The receipt
/// comes back even when the answer does not.
pub(super) fn consult(
    origin: Origin,
    model: &str,
    prompt: &str,
    pictures: &[Picture],
    stop: &AtomicBool,
) -> (Result<String>, Receipt) {
    settled(
        origin,
        model,
        Some(prompt),
        pictures,
        stop,
        Duration::from_secs(600),
        Output::Quiet,
    )
}

fn turn(
    origin: Origin,
    model: &str,
    prompt: Option<&str>,
    stop: &AtomicBool,
    timeout: Duration,
    output: Output,
) -> Result<String> {
    settled(origin, model, prompt, &[], stop, timeout, output).0
}

#[allow(clippy::too_many_arguments)]
fn settled(
    origin: Origin,
    model: &str,
    prompt: Option<&str>,
    pictures: &[Picture],
    stop: &AtomicBool,
    timeout: Duration,
    output: Output,
) -> (Result<String>, Receipt) {
    let until = || crate::native::returns(origin);
    quiet(pictures, stop, timeout, output, until, |s| match origin {
        Origin::Codex => codex(s, prompt, model),
        Origin::ClaudeCode => claude(s, prompt, model),
        Origin::Gemini => gemini(s, prompt, model),
        _ => Err("Choose a subscription reviewer".into()),
    })
}

/// One piece of work with a client, outside any chat. `until` says when it may
/// be asked again, if its plan had no room for this.
fn quiet(
    pictures: &[Picture],
    stop: &AtomicBool,
    timeout: Duration,
    output: Output,
    until: impl FnOnce() -> Option<i64>,
    work: impl FnOnce(&mut Session) -> Result<()>,
) -> (Result<String>, Receipt) {
    let mut s = Session {
        pictures,
        turn: None,
        lane: 0,
        output,
        stop,
        start: Instant::now(),
        timeout,
        tokens: (None, None),
        receipt: Receipt::default(),
        allowance: Default::default(),
        answer: String::new(),
    };
    let done = work(&mut s).and_then(|()| s.active());
    s.receipt.allowance = s.allowance.get();
    if done.is_err() && !stop.load(Ordering::Acquire) && (s.receipt.refused || !s.receipt.sent) {
        s.receipt.until = until();
    }
    (done.map(|()| s.answer), s.receipt)
}

/// The models a signed-in subscription client offers, as it names them. It
/// passes the same admission as a request and sends no prompt.
pub(super) fn models(origin: Origin) -> Result<Vec<String>> {
    if origin == Origin::Gemini {
        // Antigravity has no list that this version reads.
        return Ok(crate::protocol::GEMINI_MODELS.map(str::to_owned).to_vec());
    }
    let text = turn(
        origin,
        "",
        None,
        &AtomicBool::new(false),
        Duration::from_secs(20),
        Output::List,
    )?;
    let mut models = Vec::<String>::new();
    for model in text.lines() {
        if !models.iter().any(|m| m == model) {
            models.push(model.into());
        }
    }
    Ok(models)
}

/// One line for each model in a client's list.
fn listed<'a>(all: &'a Value, name: impl Fn(&'a Value) -> &'a Value) -> Result<String> {
    let all = all.as_array().ok_or("The client gave no list of models.")?;
    Ok(all
        .iter()
        .filter(|m| m["hidden"] != true)
        .filter_map(|m| name(m).as_str())
        .collect::<Vec<_>>()
        .join("\n"))
}

/// Start the client in an empty folder, with its own tools off.
fn codex_client(s: &Session) -> Result<(Client, Workspace)> {
    let home = crate::store::ProfileHandle::Codex.directory()?;
    // Decline custom configuration rather than relying on merging empty MCP maps.
    let config = home.join("config.toml");
    if config.exists()
        && !fs::read_to_string(config)?.lines().all(|v| {
            let v = v.trim();
            v.is_empty()
                || v.starts_with('#')
                || v == "[tui]"
                || matches!(
                    v,
                    "screen_reader_detection_done = true" | "screen_reader_detection_done = false"
                )
        })
    {
        return Err("Use a dedicated Codex profile without custom settings.".into());
    }
    let work = Workspace::new(&home)?;
    let mut cmd = launch(&home, Path::new("codex"))?;
    cmd.current_dir(&work.0);
    cmd.env("CODEX_HOME", &home).args([
        "-c",
        "cli_auth_credentials_store=\"file\"",
        "-c",
        "forced_login_method=\"chatgpt\"",
        "-c",
        "web_search=\"disabled\"",
    ]);
    for feature in [
        "apps",
        "plugins",
        "shell_tool",
        "view_image",
        "goals",
        "multi_agent",
    ] {
        cmd.args(["--disable", feature]);
    }
    cmd.args(["app-server", "--listen", "stdio://"]);
    Ok((Client::open(&mut cmd, s)?, work))
}

/// What the signed-in account may use.
struct CodexPlan {
    /// Whether credits are there, and whether the plan's own allowance is
    /// confirmed.
    room: (Option<bool>, Option<bool>),
    status: PlanStatus,
    quota: Value,
}

/// Read the account and its plan. `asks` is false for a check that sends no
/// prompt, which reports a full plan and does not pause the client.
fn codex_allowance(s: &mut Session, c: &mut Client, reserve: u8, asks: bool) -> Result<CodexPlan> {
    let account = c.rpc(s, 2, "account/read", json!({"refreshToken":false}))?;
    if account["account"]["type"] != "chatgpt"
        || !matches!(
            account["account"]["planType"].as_str(),
            Some("plus" | "pro" | "prolite" | "promax")
        )
    {
        return Err(
            "Use a verified personal Plus or Pro account in the Formation Codex profile.".into(),
        );
    }
    let quota = c.rpc(s, 3, "account/rateLimits/read", Value::Null)?;
    let Event::CodexStatus {
        credits_available,
        included,
        primary,
        secondary,
    } = crate::subscriptions::quota(&quota)?
    else {
        return Err("Invalid Codex quota".into());
    };
    let status = PlanStatus::Codex {
        credits_available,
        included,
        primary,
        secondary,
    };
    if asks && let Some(reset) = crate::subscriptions::full(&quota, reserve.into()) {
        s.full(Origin::Codex, reset, status)?;
    }
    s.plan(Origin::Codex, status)?;
    if included == Some(true) {
        // A check before there is any library has nothing to lift.
        let _ = crate::native::lift(Origin::Codex);
    }
    if [primary, secondary]
        .into_iter()
        .flatten()
        .any(|used| used + u64::from(reserve) >= 100)
        && reserve > 0
    {
        return Err("Codex quota is at the configured reserve.".into());
    }
    Ok(CodexPlan {
        room: (credits_available, included),
        status,
        quota,
    })
}

/// Open a thread that can spend nothing beyond the plan and touch nothing on
/// this computer, and confirm that the client agreed to both.
fn codex_thread(
    s: &mut Session,
    c: &mut Client,
    name: &str,
    (credits_available, included): (Option<bool>, Option<bool>),
    mut params: Value,
) -> Result<Value> {
    if credits_available == Some(true) {
        return Err(
            "Codex has credits available. Formation blocked this request to prevent credit use."
                .into(),
        );
    }
    if included != Some(true) {
        return Err(
            "Codex included usage unavailable or credit fallback unconfirmed. No prompt sent."
                .into(),
        );
    }
    if name != "ChatGPT default" {
        params["model"] = json!(name);
    }
    let start = c.rpc(s, 4, "thread/start", params)?;
    if name != "ChatGPT default" && start["model"] != name {
        return Err("The original Codex model is unavailable".into());
    }
    if !matches!(start.get("serviceTier"), Some(Value::Null)) && start["serviceTier"] != "default" {
        return Err("Standard Codex tier unconfirmed. No prompt sent.".into());
    }
    let thread = start["thread"].clone();
    if thread["ephemeral"] != true
        || thread["modelProvider"] != "openai"
        || !thread["id"].is_string()
        || start["sandbox"]["type"] != "readOnly"
        || start["sandbox"]["networkAccess"] != false
        || start["approvalPolicy"] != "never"
    {
        return Err("Codex isolation settings unconfirmed".into());
    }
    s.identify(&start["model"])?;
    Ok(thread)
}

fn codex(s: &mut Session, prompt: Option<&str>, name: &str) -> Result<()> {
    let reserve = s.reserve(Origin::Codex, prompt)?;
    let (mut c, work) = codex_client(s)?;
    c.rpc(
        s,
        1,
        "initialize",
        json!({"clientInfo":{"name":"formation","title":"Formation","version":"0.1.0"}}),
    )?;
    c.send(s, json!({"method":"initialized","params":{}}))?;
    let plan = codex_allowance(s, &mut c, reserve, prompt.is_some())?;
    if matches!(s.output, Output::List) {
        let page = c.rpc(s, 4, "model/list", json!({"limit":100}))?;
        s.answer = listed(&page["data"], |m| &m["model"])?;
        return Ok(());
    }
    let Some(prompt) = prompt else { return Ok(()) };
    let params = json!({"ephemeral":true,"modelProvider":"openai","cwd":work.0,"sandbox":"read-only","approvalPolicy":"never"});
    let thread = codex_thread(s, &mut c, name, plan.room, params)?;
    let shown = Shown::write(&work, s.pictures)?;
    if !shown.0.is_empty() {
        // The client knows which of its models read only words. It would
        // leave a picture out for one of those.
        let page = c.rpc(
            s,
            6,
            "model/list",
            json!({"limit":100,"includeHidden":true}),
        )?;
        let model = &s.receipt.model;
        let found = page["data"].as_array().into_iter().flatten();
        let kinds = found
            .filter(|m| m["model"] == **model)
            .find_map(|m| m["inputModalities"].as_array());
        if kinds.is_some_and(|k| !k.iter().any(|k| k == "image")) {
            return Err(BLIND.into());
        }
    }
    let input: Vec<Value> = (shown.0.iter())
        .map(|p| json!({"type":"localImage","path":p}))
        .chain([json!({"type":"text","text":prompt})])
        .collect();
    s.admit(Origin::Codex)?;
    let turn = c.rpc(
        s,
        5,
        "turn/start",
        json!({"threadId":thread["id"],"input":input}),
    )?;
    let id = turn["turn"]["id"].as_str().ok_or("Missing Codex turn")?;
    let mut item_id = None;
    let mut complete = false;
    loop {
        let msg = c.next(s)?;
        let p = &msg["params"];
        if msg.get("id").is_some() {
            return Err("Codex requested an action".into());
        }
        if p.get("threadId").is_some() && p["threadId"] != thread["id"] {
            continue;
        }
        if p.get("turnId").is_some() && p["turnId"] != id {
            continue;
        }
        let item = &p["item"];
        match msg["method"].as_str().unwrap_or_default() {
            "item/started" | "item/completed" => match item["type"].as_str() {
                Some("userMessage" | "reasoning") => {}
                Some("agentMessage") if item["phase"] == "commentary" => {}
                Some("agentMessage")
                    if item["phase"] == "final_answer" || item["phase"].is_null() =>
                {
                    let key = item["id"].as_str().ok_or("Missing Codex answer ID")?;
                    if item_id.as_deref().is_some_and(|prev| prev != key) {
                        return Err("Ambiguous Codex response".into());
                    }
                    item_id = Some(key.to_owned());
                    if msg["method"] == "item/completed" {
                        s.finish(&item["text"])?;
                        complete = true;
                    }
                }
                _ => return Err("Codex produced a non-text action".into()),
            },
            "item/agentMessage/delta"
                if item_id.is_some() && item_id.as_deref() == p["itemId"].as_str() && !complete =>
            {
                s.text(p["delta"].as_str().ok_or("Invalid Codex text")?)?;
            }
            "turn/completed" if p["turn"]["id"] == id => {
                if p["turn"]["error"]["codexErrorInfo"] == "usageLimitExceeded" {
                    let reset = crate::subscriptions::next(&plan.quota);
                    return s.full(Origin::Codex, reset, plan.status);
                }
                if !complete || p["turn"]["status"] != "completed" {
                    return Err("Codex did not complete the answer".into());
                }
                return Ok(());
            }
            "error" if p["willRetry"] != true => {
                if p["error"]["codexErrorInfo"] == "usageLimitExceeded" {
                    let reset = crate::subscriptions::next(&plan.quota);
                    return s.full(Origin::Codex, reset, plan.status);
                }
                return Err("Codex stream failed. Check quota and connection.".into());
            }
            _ => {}
        }
    }
}

/// What one report of Claude's allowance means for this request and the next.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Allowance {
    /// The plan covers it.
    Room,
    /// The plan covers this one and is nearly used, and the report does not
    /// rule out that more would be paid for. Nothing more is asked until the
    /// window resets.
    Last(Option<i64>),
    /// The plan refused this request, and nothing could be paid instead.
    Full(Option<i64>),
    /// Paid use, or a report this version cannot read. Its owner decides.
    Unclear,
}

fn claude_allowance(info: &Value) -> Allowance {
    // Claude Code can confirm allowance without giving a percentage. An
    // absent fraction is never used to infer quota or clear a reserve.
    let fraction = info["utilization"].as_f64();
    let paid = info["rateLimitType"] == "overage"
        || !matches!(info.get("isUsingOverage"), None | Some(Value::Bool(false)))
        || !(info["overageStatus"].is_null() || info["overageStatus"] == "rejected");
    let readable = info["utilization"].is_null() || fraction.is_some_and(|f| f >= 0.);
    if paid || !readable {
        return Allowance::Unclear;
    }
    let reset = info["resetsAt"].as_i64().filter(|at| *at > 0);
    // One window or one model's share of it. Any other limit is not the plan's.
    let window = info["rateLimitType"]
        .as_str()
        .is_some_and(|w| w.starts_with("five_hour") || w.starts_with("seven_day"));
    match info["status"].as_str() {
        Some("rejected") if window => Allowance::Full(reset),
        Some("allowed" | "allowed_warning") if fraction.is_some_and(|f| f > 1.) => {
            Allowance::Unclear
        }
        Some("allowed") if fraction != Some(1.) => Allowance::Room,
        // With paid use refused, the plan itself is what ends, and says so.
        Some("allowed" | "allowed_warning") if info["overageStatus"] == "rejected" => {
            Allowance::Room
        }
        Some("allowed" | "allowed_warning") if window => Allowance::Last(reset),
        _ => Allowance::Unclear,
    }
}

/// Keep what the client says about the plan's allowance, and stop on a limit,
/// on overage and on anything that is not clearly allowed.
fn claude_limits(s: &mut Session, info: &Value) -> Result<()> {
    let window = match info["rateLimitType"].as_str() {
        Some("five_hour") => Some(Window::FiveHour),
        Some("seven_day") => Some(Window::SevenDay),
        _ => None,
    };
    let used = window.and(info["utilization"].as_f64().and_then(percent));
    let status = |limited| PlanStatus::Claude {
        window,
        used,
        limited,
    };
    match claude_allowance(info) {
        Allowance::Full(reset) => return s.full(Origin::ClaudeCode, reset, status(true)),
        Allowance::Unclear => {
            crate::native::block(Origin::ClaudeCode)?;
            s.plan(Origin::ClaudeCode, status(true))?;
            return Err(
                "Claude reported overage or unknown allowance. Paused. Check /usage and billing."
                    .into(),
            );
        }
        // A conversation asks again and again in one sitting, so it ends here.
        Allowance::Last(reset) if matches!(s.output, Output::Talk) => {
            return s.full(Origin::ClaudeCode, reset, status(true));
        }
        Allowance::Last(reset) => {
            crate::native::pause(Origin::ClaudeCode, reset)?;
        }
        Allowance::Room => {}
    }
    if window.is_some() {
        s.plan(Origin::ClaudeCode, status(false))?;
    }
    Ok(())
}

/// One message with its pictures first, as Claude Code reads it from a stream.
fn spoken(prompt: &str, pictures: &[Picture]) -> Value {
    let mut content: Vec<Value> = pictures
        .iter()
        .map(|p| {
            json!({"type":"image",
                "source":{"type":"base64","media_type":p.media,"data":p.data}})
        })
        .collect();
    content.push(json!({"type":"text","text":prompt}));
    json!({"type":"user","message":{"role":"user","content":content}})
}

fn claude(s: &mut Session, prompt: Option<&str>, name: &str) -> Result<()> {
    s.reserve(Origin::ClaudeCode, prompt)?;
    let account = crate::claude::check_account(true)?;
    let home = account.home.clone();
    s.plan(
        Origin::ClaudeCode,
        PlanStatus::Claude {
            window: None,
            used: None,
            limited: false,
        },
    )?;
    let listing = matches!(s.output, Output::List);
    if prompt.is_none() && !listing {
        return Ok(());
    }
    let work = Workspace::new(&home)?;
    let mut cmd = launch(&home, &home.join("claude"))?;
    cmd.current_dir(&work.0);
    if listing || !s.pictures.is_empty() {
        cmd.args(["--input-format", "stream-json"]);
    }
    if !listing && name != "Claude Code default" {
        cmd.args(["--model", name]);
    }
    cmd.env("CLAUDE_CONFIG_DIR", home.join("config"))
        .env("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1")
        .args([
            "--safe-mode",
            "--tools",
            "",
            "--strict-mcp-config",
            "--no-chrome",
            "--permission-mode",
            "dontAsk",
            "--setting-sources",
            "",
            "--disable-slash-commands",
            "--max-turns",
            "1",
            "--no-session-persistence",
            "--verbose",
            "--output-format",
            "stream-json",
            "--include-partial-messages",
            "-p",
        ]);
    let mut c = Client::open(&mut cmd, s)?;
    let Some(prompt) = prompt else {
        c.send(
            s,
            json!({"type":"control_request","request_id":"models","request":{"subtype":"initialize"}}),
        )?;
        loop {
            let msg = c.next(s)?;
            if msg["type"] == "control_response" {
                let models = &msg["response"]["response"]["models"];
                s.answer = listed(models, |m| &m["resolvedModel"])?;
                return Ok(());
            }
        }
    };
    // Do not send to a different sign-in after starting the client.
    s.active()?;
    if crate::claude::check_account(true)? != account {
        return Err("Claude account changed. Verify /usage again. No prompt sent.".into());
    }
    s.admit(Origin::ClaudeCode)?;
    // EOF is part of the CLI's request framing. Never close a partially
    // written prompt as a successful input. Client::drop kills before wait.
    if s.pictures.is_empty() {
        c.write_input(s, prompt.as_bytes())?;
    } else {
        c.send(s, spoken(prompt, s.pictures))?;
    }
    drop(c.child.stdin.take());
    let mut ready = false;
    let mut text_block = false;
    let mut identified = false;
    loop {
        let msg = c.next(s)?;
        let event = &msg["event"];
        // The client would go on and ask again by itself, and one whole answer
        // could not come of it. Stop here, so nothing more of the plan is used.
        let cut = msg["type"] == "stream_event"
            && event["type"] == "message_delta"
            && event["delta"]["stop_reason"] == "max_tokens";
        // Usage first, so an answer that is refused below still counts.
        if msg["type"] == "result" || cut {
            let usage = if cut { &event["usage"] } else { &msg["usage"] };
            let count = |key: &str| usage[key].as_u64();
            s.receipt.output = count("output_tokens");
            s.receipt.cached = count("cache_read_input_tokens");
            s.receipt.input = count("input_tokens").map(|n| {
                n.saturating_add(s.receipt.cached.unwrap_or(0))
                    .saturating_add(count("cache_creation_input_tokens").unwrap_or(0))
            });
        }
        if cut {
            return Err(crate::api::CAPPED.into());
        }
        match (msg["type"].as_str(), msg["subtype"].as_str()) {
            (Some("rate_limit_event"), _) => {
                claude_limits(s, &msg["rate_limit_info"])?;
            }
            (Some("system"), Some("init")) => {
                if msg["tools"] != json!([])
                    || msg["mcp_servers"] != json!([])
                    || msg["apiKeySource"] != "none"
                {
                    return Err("Claude Code requires a subscription and no tools".into());
                }
                ready = true;
            }
            (Some("stream_event"), _) if ready => match event["type"].as_str() {
                Some("message_start") => {
                    if name != "Claude Code default" && event["message"]["model"] != name {
                        return Err("Claude returned a different model. Check usage.".into());
                    }
                    s.identify(&event["message"]["model"])?;
                    identified = true;
                }
                Some("content_block_start") => match event["content_block"]["type"].as_str() {
                    Some("text") => text_block = true,
                    Some("thinking" | "redacted_thinking") => text_block = false,
                    _ => return Err("Claude Code requested an action".into()),
                },
                Some("content_block_delta")
                    if text_block && event["delta"]["type"] == "text_delta" =>
                {
                    s.text(
                        event["delta"]["text"]
                            .as_str()
                            .ok_or("Invalid Claude text")?,
                    )?
                }
                Some("content_block_stop") => text_block = false,
                _ => {}
            },
            (Some("result"), Some("success"))
                if ready
                    && identified
                    && msg["is_error"] == false
                    && msg["num_turns"] == 1
                    && msg["stop_reason"] == "end_turn" =>
            {
                let count = |key: &str| msg["usage"][key].as_i64().filter(|n| *n >= 0);
                s.tokens = (count("input_tokens"), count("output_tokens"));
                return s.finish(&msg["result"]);
            }
            (Some("result"), _) => {
                return Err("Claude Code did not finish. Check plan, login and limits.".into());
            }
            _ => {}
        }
    }
}

// A fresh workspace keeps project rules, history and files out of CLI context.
struct Workspace(PathBuf);
impl Workspace {
    fn new(home: &Path) -> Result<Self> {
        // One worker may ask for several runs at once. The first has the
        // plain name and the rest are numbered.
        let pid = std::process::id();
        for n in 0..64 {
            let dir = home.join(match n {
                0 => format!("question-{pid}"),
                n => format!("question-{pid}-{n}"),
            });
            match fs::DirBuilder::new().mode(0o700).create(&dir) {
                Ok(()) => return Ok(Self(dir)),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(e.into()),
            }
        }
        Err("Too many requests are running at once.".into())
    }
    /// What tells this request's files from another's.
    fn tag(&self) -> &str {
        let name = self.0.file_name().and_then(|n| n.to_str());
        name.and_then(|n| n.strip_prefix("question-"))
            .unwrap_or_default()
    }
}
impl Drop for Workspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir(&self.0);
    }
}

const BLIND: &str = "This Codex model reads only words. Nothing was sent. Choose another model, or leave the pictures out.";

/// Pictures as files in the client's own empty folder while it reads them.
/// Handing them over by name keeps them out of what the client repeats.
struct Shown(Vec<PathBuf>);
impl Shown {
    fn write(work: &Workspace, pictures: &[Picture]) -> Result<Self> {
        use base64::{Engine, prelude::BASE64_STANDARD};
        let mut shown = Self(vec![]);
        for (i, p) in pictures.iter().enumerate() {
            let end = if p.media == "image/png" { "png" } else { "jpg" };
            let path = work.0.join(format!("picture-{}.{end}", i + 1));
            let mut file = fs::File::options()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&path)?;
            shown.0.push(path);
            file.write_all(&BASE64_STANDARD.decode(&p.data)?)?;
        }
        Ok(shown)
    }
}
impl Drop for Shown {
    fn drop(&mut self) {
        for path in &self.0 {
            let _ = fs::remove_file(path);
        }
    }
}

// Antigravity saves only non-default values. Its documented credit default
// is off. Require that default or an explicit false AND pin the session off.
fn gemini_credits_off(home: &Path) -> Result<bool> {
    use std::os::unix::fs::OpenOptionsExt;
    #[derive(serde::Deserialize)]
    struct Settings {
        #[serde(default, rename = "useG1Credits")]
        credits: bool,
    }
    let mut path = home.to_owned();
    for dir in [".gemini", "antigravity-cli"] {
        path.push(dir);
        match path.symlink_metadata() {
            Ok(meta) if !meta.is_dir() => return Ok(false),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(true),
            Err(e) => return Err(e.into()),
            _ => {}
        }
    }
    let file = match fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path.join("settings.json"))
    {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(true),
        Err(e) => return Err(e.into()),
    };
    if !file.metadata()?.is_file() {
        return Ok(false);
    }
    let mut data = Vec::new();
    file.take(262145).read_to_end(&mut data)?;
    if data.len() > 262144 || !matches!(data.iter().find(|b| !b.is_ascii_whitespace()), Some(b'{'))
    {
        return Ok(false);
    }
    Ok(!serde_json::from_slice::<Settings>(&data)?.credits)
}

fn gemini(s: &mut Session, prompt: Option<&str>, name: &str) -> Result<()> {
    let reserve = s.reserve(Origin::Gemini, prompt)?;
    let home = crate::store::ProfileHandle::Antigravity.directory()?;
    if !gemini_credits_off(&home).unwrap_or(false) {
        s.plan(Origin::Gemini, PlanStatus::GeminiCreditsBlocked)?;
        if prompt.is_none() {
            return Ok(());
        }
        return Err("Gemini AI credits enabled or setting unreadable. No prompt sent.".into());
    }
    let work = Workspace::new(&home)?;
    let make = || -> Result<Command> {
        let mut cmd = launch(&home, Path::new("agy"))?;
        cmd.current_dir(&work.0);
        Ok(cmd)
    };
    // Compare only in memory. Never persist or print the native account label.
    let login = |s: &Session| -> Result<String> {
        let line = Client::open(make()?.args(["login", "--status"]), s)?.status_line(s)?;
        let label = line
            .strip_prefix("Signed in as ")
            .and_then(|v| v.strip_suffix(" (Google OAuth)."))
            .filter(|v| !v.is_empty() && v.len() <= 512)
            .filter(|v| !v.chars().any(|c| c.is_whitespace() || c.is_control()))
            .ok_or("Sign in with Google using agy login.")?;
        Ok(label.to_owned())
    };
    let account = login(s)?;
    let recheck = |s: &Session| -> Result<()> {
        if login(s).as_ref().ok() != Some(&account) {
            s.active()?;
            s.plan(Origin::Gemini, PlanStatus::Unavailable)?;
            return Err("Gemini sign-in changed or unavailable. No prompt sent.".into());
        }
        if !gemini_credits_off(&home).unwrap_or(false) {
            s.plan(Origin::Gemini, PlanStatus::GeminiCreditsBlocked)?;
            return Err("Gemini credit settings changed. No prompt sent.".into());
        }
        Ok(())
    };
    let settings=json!({"toolPermission":"request-review","allowNonWorkspaceAccess":false,"useG1Credits":false,
        "permissions":{"deny":["command(*)","read_file(*)","write_file(*)","read_url(*)","mcp(*)","execute_url(*)","download_url(*)"]}}).to_string();
    let usage = Client::open(
        make()?.args(["--no-server", "--settings", &settings, "usage", "--json"]),
        s,
    )?;
    let report: Value =
        serde_json::from_str(&usage.status_line(s)?).map_err(|_| "Invalid Gemini quota report.")?;
    recheck(s)?;
    let mut groups = report["command"]["data"]["groups"]
        .as_array()
        .ok_or("Unknown Gemini quota")?
        .iter()
        .filter(|g| g["name"] == "Gemini Models");
    let buckets = groups
        .next()
        .filter(|_| groups.next().is_none())
        .and_then(|g| g["buckets"].as_array())
        .filter(|b| report["status"] == "SUCCESS" && !b.is_empty())
        .ok_or("Unknown Gemini quota")?;
    let mut minimum = 1.0f64;
    // When the last of the windows without room resets.
    let mut reset = Some(0);
    for bucket in buckets {
        let remaining = bucket["remaining_fraction"]
            .as_f64()
            .filter(|v| (0.0..=1.0).contains(v))
            .ok_or("Unknown Gemini quota")?;
        minimum = minimum.min(remaining);
        if remaining <= f64::from(reserve) / 100. {
            let at = bucket["reset_time"].as_str().and_then(instant);
            reset = reset.zip(at).map(|(a, b)| a.max(b));
        }
    }
    let available = minimum > 0.;
    let status = PlanStatus::Gemini {
        minimum_remaining: percent(minimum).unwrap(),
        available,
    };
    if prompt.is_some() && minimum <= f64::from(reserve) / 100. {
        return s.full(Origin::Gemini, reset, status);
    }
    s.plan(Origin::Gemini, status)?;
    if available {
        let _ = crate::native::lift(Origin::Gemini);
    }
    let Some(prompt) = prompt else { return Ok(()) };
    let agent = TextProfile::create(&home, work.tag())?;
    let mut c = Client::open(
        make()?.args([
            "--no-server",
            "--agent",
            &agent.name,
            "--model",
            name,
            "--disable-slash-commands",
            "--sandbox",
            "--settings",
            &settings,
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
        ]),
        s,
    )?;
    let hello = c.next(s)?;
    if hello["event"] != "init"
        || hello["init"]["agent"] != agent.name
        || hello["init"]["model"] != name
        || hello["init"]["permission_mode"] != "request-review"
    {
        return Err("Antigravity model or permissions unconfirmed".into());
    }
    recheck(s)?;
    s.admit(Origin::Gemini)?;
    c.send(s, json!({"event":"user","message":{"content":prompt}}))?;
    drop(c.child.stdin.take());
    loop {
        let msg = c.next(s)?;
        match msg["event"].as_str() {
            Some("permission_request" | "tool_call" | "tool_request" | "approval_request") => {
                return Err("Antigravity requested an action".into());
            }
            Some("step_update") => {
                let step = &msg["step_update"];
                if step["tool_name"]
                    .as_str()
                    .is_some_and(|name| !name.is_empty())
                {
                    return Err("Antigravity requested a tool".into());
                }
                match step["step_type"].as_str() {
                    Some("agent_response") => s.text(step["text_delta"].as_str().unwrap_or(""))?,
                    Some("user_input") => {}
                    Some("tool") => return Err("Antigravity requested a tool".into()),
                    _ => return Err("Antigravity produced a non-text step".into()),
                }
            }
            Some("result") => {
                let result = &msg["result"];
                if result["status"] != "SUCCESS" || result["num_turns"] != 1 {
                    return Err("Gemini did not complete. Check agy models and usage.".into());
                }
                return s.finish(&result["response"]);
            }
            Some("error") => return Err("Antigravity could not start the question".into()),
            _ => return Err("Unrecognized Antigravity event".into()),
        }
    }
}

// Retry a saved live turn, not a caller-supplied prompt or destination.
// Copy the rest atomically, including partial answers and their failure labels.
pub fn retry(
    db: &mut Store,
    project: i64,
    id: i64,
    turn: i64,
    intent: &crate::store::Intent,
) -> Result<()> {
    let original = db.thread(id)?;
    if original.role_run {
        return Err("Review a new handoff in Develop before running this role again.".into());
    }
    let turns = db.turns(id)?;
    let lane = turns
        .iter()
        .position(|t| t.id == turn)
        .ok_or("Reopen the selected answer")?;
    let prompt = &turns[lane].prompt;
    if !original.live
        || turns.len() != original.sources.len()
        || prompt.trim().is_empty()
        || prompt.starts_with('/')
        || prompt.contains('\0')
        || turns
            .iter()
            .enumerate()
            .any(|(i, t)| t.lane != i || t.prompt != *prompt || t.state == "streaming")
    {
        return Err("Choose a finished live comparison".into());
    }
    let src = &original.sources[lane];
    let model = &src.model;
    let mut local = vec![];
    let mut remote = vec![];
    let label = match src.origin {
        Origin::Ollama if lane == 0 && *model == original.model => {
            let messages = ollama::messages(vec![], prompt)?;
            let client = Ollama::loopback();
            let cost = client.verify(model)?;
            budget::authorize_local(&mut db.db, project, &[cost])?;
            local.push((lane, model.clone(), client, messages));
            "Ollama"
        }
        Origin::Codex | Origin::ClaudeCode | Origin::Gemini => {
            let label = match src.origin {
                Origin::Codex => "Codex",
                Origin::ClaudeCode => "Claude",
                Origin::Gemini if crate::protocol::GEMINI_MODELS.contains(&model.name.as_str()) => {
                    "Gemini"
                }
                _ => return Err("Unsupported retry model".into()),
            };
            remote.push((
                lane,
                Route {
                    origin: src.origin,
                    name: model.name.clone(),
                    prompt: prompt.clone(),
                },
            ));
            label
        }
        _ => return Err("Unsupported live route".into()),
    };
    let tx = db.db.transaction()?;
    let title = format!("{label} retry · {}", auto_title(prompt));
    tx.execute(
        "INSERT INTO threads(project,title,model,digest,parent) VALUES(?,?,?,?,?)",
        params![
            project,
            title,
            original.model.name,
            original.model.digest,
            id
        ],
    )?;
    let thread = tx.last_insert_rowid();
    for (i, (t, s)) in turns.iter().zip(&original.sources).enumerate() {
        if i == lane {
            tx.execute(
                "INSERT INTO turns(thread,prompt,state) VALUES(?,?,'streaming')",
                params![thread, prompt],
            )?;
        } else {
            tx.execute("INSERT INTO turns(thread,prompt,answer,state,input_tokens,output_tokens,duration_ns,created)
                SELECT ?,prompt,answer,state,input_tokens,output_tokens,duration_ns,created FROM turns WHERE thread=? AND id=?",
                params![thread,id,t.id])?;
        }
        let new_turn = tx.last_insert_rowid();
        if i == lane {
            let task = crate::scores::saved_task(&tx, s.turn)?;
            crate::scores::stage(&tx, new_turn, task, prompt, true)?;
        }
        tx.execute("INSERT INTO live_routes(thread,position,turn,origin,model,digest,problem,source_thread,source_turn,series,attempt)
            SELECT ?1,position,?2,origin,model,digest,?3,?4,?5,series,
                CASE WHEN ?5 IS NULL THEN
                    (SELECT max(v.attempt)+1 FROM live_routes v WHERE v.series=l.series AND v.origin=l.origin)
                ELSE attempt END
            FROM live_routes l WHERE l.turn=?6 AND l.thread=?7",
            params![thread,new_turn,(i!=lane).then_some(&t.problem),
            (i!=lane).then_some(s.chat),(i!=lane).then_some(s.turn),t.id,id])?;
    }
    crate::native::stage(&tx, thread, intent)?;
    tx.commit()?;
    crate::stream(db, thread, local, remote)
}

/// A time such as 2027-01-01T05:00:00Z, in seconds since 1970.
fn instant(text: &str) -> Option<i64> {
    rusqlite::Connection::open_in_memory()
        .ok()?
        .query_row(
            "SELECT unixepoch(?1) WHERE ?1 GLOB '????-??-??T*'",
            [text],
            |r| r.get::<_, Option<i64>>(0),
        )
        .ok()?
}

fn percent(fraction: f64) -> Option<u8> {
    (0.0..=1.0)
        .contains(&fraction)
        .then(|| (fraction * 100.).floor() as u8)
}

// Run only the requested status checks. No thread/start, prompt, or API fallback.
pub fn check_usage(codex_on: bool, claude_on: bool, google_on: bool) -> Result<()> {
    probe([codex_on, claude_on, google_on])?;
    crate::emit(Event::UsageChecked)
}

pub fn probe([codex_on, claude_on, google_on]: [bool; 3]) -> Result<[Option<PlanStatus>; 3]> {
    let (tx, rx) = mpsc::sync_channel(8);
    for (enabled, origin) in [
        (codex_on, Origin::Codex),
        (claude_on, Origin::ClaudeCode),
        (google_on, Origin::Gemini),
    ] {
        if !enabled {
            continue;
        }
        let tx = tx.clone();
        std::thread::spawn(move || {
            let mut s = Session {
                pictures: &[],
                turn: None,
                lane: 0,
                output: Output::Stream(&tx),
                stop: &AtomicBool::new(false),
                start: Instant::now(),
                timeout: Duration::from_secs(18),
                tokens: (None, None),
                receipt: Receipt::default(),
                allowance: Default::default(),
                answer: String::new(),
            };
            let result = match origin {
                Origin::Codex => codex(&mut s, None, ""),
                Origin::ClaudeCode => claude(&mut s, None, ""),
                Origin::Gemini => gemini(&mut s, None, ""),
                _ => unreachable!(),
            };
            if result.is_err() {
                let _ = s.plan(origin, PlanStatus::Unavailable);
            }
        });
    }
    drop(tx);
    let mut reports = [None; 3];
    for update in rx {
        if let Update::Plan(_, origin, status) = update {
            if let Some(i) = crate::protocol::NATIVE.iter().position(|&o| o == origin) {
                reports[i] = Some(status);
            }
            crate::emit(Event::Plan { origin, status })?;
        }
    }
    Ok(reports)
}

// Use an exclusive, per-process definition in the dedicated agy profile.
// Never replace user settings, and never rely on the tool list as a sandbox.
struct TextProfile {
    name: String,
    path: PathBuf,
}
impl TextProfile {
    fn definition(name: &str) -> String {
        format!(
            "---
name: {name}
description: Answer a self-contained question in plain text.
excludeDefaultComponents: true
tools: []
---
Answer the user's question directly in plain text. Do not use tools.\n"
        )
    }
    fn create(home: &Path, tag: &str) -> Result<Self> {
        use std::os::unix::fs::OpenOptionsExt;
        let mut dir = home.to_owned();
        for component in [".gemini", "config", "agents"] {
            dir.push(component);
            if let Err(e) = fs::DirBuilder::new().mode(0o700).create(&dir)
                && e.kind() != std::io::ErrorKind::AlreadyExists
            {
                return Err(e.into());
            }
            if !fs::symlink_metadata(&dir)?.is_dir() {
                return Err("Invalid agy profile directory".into());
            }
        }
        let name = format!("formation-text-{tag}");
        let path = dir.join(format!("{name}.md"));
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)?;
        let profile = Self { name, path };
        file.write_all(Self::definition(&profile.name).as_bytes())?;
        Ok(profile)
    }
}
impl Drop for TextProfile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

// A killed process cannot run its destructors. Only reclaim a matching pair in
// the dedicated private home under the writer lease. Never recurse into a project.
pub(crate) fn recover_profiles(root: &Path) {
    if !Path::new("/proc/self").is_dir() {
        return;
    }
    let home = root.join("antigravity");
    let mut dir = home.clone();
    for component in ["", ".gemini", "config", "agents"] {
        if !component.is_empty() {
            dir.push(component);
        }
        let Ok(meta) = fs::symlink_metadata(&dir) else {
            return;
        };
        if !meta.is_dir() || meta.mode() & 0o022 != 0 || (dir == home && meta.mode() & 0o077 != 0) {
            return;
        }
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let filename = entry.file_name();
        let Some(name) = filename.to_str().and_then(|n| n.strip_suffix(".md")) else {
            continue;
        };
        let Some(tag) = name.strip_prefix("formation-text-") else {
            continue;
        };
        let (id, n) = tag.split_once('-').unwrap_or((tag, ""));
        let Ok(pid) = id.parse::<u32>() else {
            continue;
        };
        let expected = match n.parse::<u8>() {
            Ok(n) if n > 0 => format!("{pid}-{n}"),
            _ => pid.to_string(),
        };
        if pid == 0
            || tag != expected
            || !matches!(
                Path::new("/proc").join(pid.to_string()).try_exists(),
                Ok(false)
            )
        {
            continue;
        }
        let work = home.join(format!("question-{tag}"));
        let definition = TextProfile::definition(name);
        if fs::symlink_metadata(&work).is_ok_and(|m| m.is_dir() && m.mode() & 0o077 == 0)
            && fs::symlink_metadata(entry.path()).is_ok_and(|m| {
                m.is_file() && m.mode() & 0o077 == 0 && m.len() == definition.len() as u64
            })
            && fs::read_to_string(entry.path()).is_ok_and(|text| text == definition)
            && fs::remove_file(entry.path()).is_ok()
        {
            let _ = fs::remove_dir(work);
        }
    }
}

#[cfg(test)]
mod workspaces {
    use super::*;

    #[test]
    fn requests_at_once_get_their_own_folders_and_a_lost_one_is_reclaimed() {
        let root = std::env::temp_dir().join(format!("formation-work-{}", std::process::id()));
        let home = root.join("antigravity");
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&home)
            .unwrap();
        let (one, two) = (
            Workspace::new(&home).unwrap(),
            Workspace::new(&home).unwrap(),
        );
        assert_ne!(one.0, two.0);
        let mine = TextProfile::create(&home, two.tag()).unwrap();
        // The same pair, left by a process that no longer exists.
        let lost = home.join("question-4000000-2");
        fs::DirBuilder::new().mode(0o700).create(&lost).unwrap();
        let left = TextProfile::create(&home, "4000000-2").unwrap();
        let odd = TextProfile::create(&home, "4000000-02").unwrap();
        recover_profiles(&root);
        assert!(!left.path.exists() && !lost.exists());
        assert!(mine.path.exists() && two.0.exists() && odd.path.exists());
        drop((one, two, mine, left, odd));
        fs::remove_dir_all(&root).unwrap();
    }
}

#[cfg(test)]
mod allowance_tests {
    use super::*;

    #[test]
    fn only_the_plans_own_window_is_waited_out() {
        let of = |changes: Value| {
            let mut info = json!({"status":"allowed","rateLimitType":"five_hour",
                "utilization":0.5,"isUsingOverage":false,"resetsAt":1_900_000_000});
            for (key, value) in changes.as_object().unwrap() {
                info[key] = value.clone();
            }
            claude_allowance(&info)
        };
        let reset = Some(1_900_000_000);
        use Allowance::*;
        for (report, means) in [
            (json!({}), Room),
            (json!({"utilization":null}), Room),
            (json!({"status":"rejected"}), Full(reset)),
            (json!({"status":"rejected","utilization":1.04}), Full(reset)),
            (
                json!({"status":"rejected","overageStatus":"rejected"}),
                Full(reset),
            ),
            (
                json!({"status":"rejected","rateLimitType":"seven_day_opus"}),
                Full(reset),
            ),
            (json!({"status":"rejected","resetsAt":null}), Full(None)),
            (json!({"status":"allowed_warning"}), Last(reset)),
            (json!({"utilization":1.0}), Last(reset)),
            (
                json!({"status":"allowed_warning","overageStatus":"rejected"}),
                Room,
            ),
            // Paid use, or nothing this version can read.
            (json!({"isUsingOverage":true}), Unclear),
            (json!({"isUsingOverage":"no"}), Unclear),
            (json!({"status":"rejected","isUsingOverage":true}), Unclear),
            (
                json!({"status":"rejected","overageStatus":"allowed"}),
                Unclear,
            ),
            (
                json!({"status":"rejected","overageStatus":"allowed_warning"}),
                Unclear,
            ),
            (json!({"rateLimitType":"overage"}), Unclear),
            (
                json!({"status":"rejected","rateLimitType":"credits"}),
                Unclear,
            ),
            (json!({"status":"rejected","rateLimitType":null}), Unclear),
            (json!({"status":"paused"}), Unclear),
            (json!({"status":null}), Unclear),
            (json!({"utilization":"most"}), Unclear),
            (json!({"utilization":1.2}), Unclear),
            (json!({"status":"rejected","utilization":-1}), Unclear),
        ] {
            assert_eq!(of(report.clone()), means, "{report}");
        }
    }

    #[test]
    fn a_reset_is_read_only_as_a_whole_time() {
        assert_eq!(instant("2027-01-15T08:00:00Z"), Some(1_800_000_000));
        assert_eq!(instant("2027-01-15T10:00:00.5+02:00"), Some(1_800_000_000));
        for wrong in [
            "",
            "now",
            "2027-01-15",
            "1800000000",
            "2027-13-45T99:00:00Z",
        ] {
            assert_eq!(instant(wrong), None, "{wrong}");
        }
    }
}
