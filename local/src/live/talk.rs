//! A conversation in which the agent works with Formation's own tools. The
//! client runs as it does for one question: its own tools are off, its folder
//! is empty and its account is checked. Each tool call comes here over the
//! client's own pipe, so there is no extra process, socket or command.
use super::*;

/// What a client is given to work with, and where its words go.
pub(crate) trait Desk {
    /// Each tool's `name`, `description` and `inputSchema`.
    fn tools(&self) -> Vec<Value>;
    /// Do one step. Whether it worked, and what to tell the agent.
    fn call(&mut self, name: &str, args: &Value) -> (bool, String);
    /// The next words of a reply that is still being written.
    fn typing(&mut self, words: &str);
    /// One whole passage of the agent's reply.
    fn said(&mut self, text: &str) -> Result<()>;
    /// The owner's messages that have not left yet, oldest first.
    fn waiting(&mut self) -> Result<Vec<Letter>>;
    /// This one is about to leave.
    fn sent(&mut self, seq: i64) -> Result<()>;
    /// The agent has it.
    fn read(&mut self, seq: i64) -> Result<()>;
    /// The client refused it, so it has not left after all.
    fn refused(&mut self, seq: i64) -> Result<()>;
}

#[derive(Clone)]
pub(crate) struct Letter {
    pub seq: i64,
    pub text: String,
}

pub(crate) const STOPPED: &str = "Stopped";
pub(crate) const LONG: &str = "It worked for an hour without finishing, so it was stopped.";
const SILENT: &str = "The client stopped answering. What it used is not confirmed.";
const HOUR: Duration = Duration::from_secs(3600);
const SILENCE: Duration = Duration::from_secs(600);
/// How long a client may take to begin with a message it was given last.
const GRACE: Duration = Duration::from_secs(30);
/// Turns in which the client may use tools before it has to end.
const TURNS: &str = "300";

/// Everything one exchange starts with.
pub(crate) struct Opening<'a> {
    pub origin: Origin,
    pub model: &'a str,
    /// Fixed text. It is an argument of the client, which others can list.
    pub rules: &'a str,
    /// The conversation so far and the owner's message.
    pub text: &'a str,
    /// The messages that `text` carries.
    pub letters: Vec<i64>,
}

/// Let the agent work until it has answered everything, and hand it what the
/// owner says meanwhile. The receipt comes back however it ends.
pub(crate) fn converse(
    opening: &Opening,
    desk: &mut dyn Desk,
    stop: &AtomicBool,
) -> (Result<()>, Receipt) {
    let mut s = Session {
        pictures: &[],
        turn: None,
        lane: 0,
        output: Output::Talk,
        stop,
        start: Instant::now(),
        timeout: HOUR,
        tokens: (None, None),
        receipt: Receipt::default(),
        allowance: Default::default(),
        answer: String::new(),
    };
    let done = match opening.origin {
        Origin::Codex => codex(&mut s, opening, desk),
        Origin::ClaudeCode => claude(&mut s, opening, desk),
        _ => Err("Choose Claude Code or Codex for a conversation.".into()),
    };
    let done = match done {
        Err(_) if stop.load(Ordering::Acquire) => Err(STOPPED.into()),
        Err(_) if s.start.elapsed() > HOUR => Err(LONG.into()),
        done => done,
    };
    s.receipt.allowance = s.allowance.get();
    (done, s.receipt)
}

impl Client {
    /// The next message, or none within a tenth of a second.
    fn poll(&self, s: &Session) -> Result<Option<Value>> {
        s.active()?;
        match self.lines.recv_timeout(Duration::from_millis(100)) {
            Ok(Some(line)) => serde_json::from_str(&line)
                .map(Some)
                .map_err(|_| "Invalid native stream".into()),
            Ok(None) => Err("Invalid native stream".into()),
            Err(mpsc::RecvTimeoutError::Timeout) => Ok(None),
            Err(_) => Err("Client disconnected. Check login, quota and network.".into()),
        }
    }

    /// Ask the client to end its turn, and give it a moment to say that it
    /// did. It is killed right after either way.
    fn wind_down(&mut self, msg: &Value, ended: impl Fn(&Value) -> bool) {
        let Some(pipe) = self.child.stdin.as_mut() else {
            return;
        };
        if pipe.write_all(format!("{msg}\n").as_bytes()).is_err() {
            return;
        }
        let until = Instant::now() + Duration::from_secs(3);
        while let Ok(Some(line)) = self
            .lines
            .recv_timeout(until.saturating_duration_since(Instant::now()))
        {
            if serde_json::from_str::<Value>(&line).is_ok_and(|m| ended(&m)) {
                return;
            }
        }
    }
}

fn add(total: &mut Option<u64>, more: &Value) {
    if let Some(more) = more.as_u64() {
        *total = Some(total.unwrap_or(0).saturating_add(more));
    }
}

/// Plain text out of a message's content, in either shape.
fn words(content: &Value) -> String {
    match content {
        Value::String(text) => text.clone(),
        Value::Array(parts) => parts
            .iter()
            .filter_map(|p| p["text"].as_str())
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}

/// Mark what the client showed it has taken up.
fn taken(out: &mut Vec<Letter>, text: &str, desk: &mut dyn Desk) -> Result<()> {
    let (read, rest) = std::mem::take(out)
        .into_iter()
        .partition::<Vec<_>, _>(|l| text.contains(l.text.as_str()));
    *out = rest;
    read.iter().try_for_each(|l| desk.read(l.seq))
}

const SERVER: &str = "formation";
const PREFIX: &str = "mcp__formation__";

fn claude(s: &mut Session, opening: &Opening, desk: &mut dyn Desk) -> Result<()> {
    s.reserve(Origin::ClaudeCode, Some(opening.text))?;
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
    let work = Workspace::new(&home)?;
    let mut cmd = launch(&home, &home.join("claude"))?;
    cmd.current_dir(&work.0);
    if opening.model != "Claude Code default" {
        cmd.args(["--model", opening.model]);
    }
    let servers = json!({"mcpServers":{SERVER:{"type":"sdk","name":SERVER}}}).to_string();
    cmd.env("CLAUDE_CONFIG_DIR", home.join("config"))
        .env("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1")
        .args([
            "--safe-mode",
            "--tools",
            "",
            "--strict-mcp-config",
            "--mcp-config",
            &servers,
            "--allowedTools",
            "mcp__formation",
            "--no-chrome",
            "--permission-mode",
            "dontAsk",
            "--setting-sources",
            "",
            "--disable-slash-commands",
            "--max-turns",
            TURNS,
            "--no-session-persistence",
            "--system-prompt",
            opening.rules,
            "--verbose",
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
            "--include-partial-messages",
            "--replay-user-messages",
            "-p",
        ]);
    let mut c = Client::open(&mut cmd, s)?;
    let done = claude_work(s, &mut c, opening, desk, &account);
    if done.is_err() && s.stop.load(Ordering::Acquire) {
        c.wind_down(
            &json!({"type":"control_request","request_id":"stop","request":{"subtype":"interrupt"}}),
            |m| m["type"] == "result",
        );
    }
    done
}

fn claude_say(c: &mut Client, s: &Session, text: &str) -> Result<()> {
    c.send(
        s,
        json!({"type":"user","message":{"role":"user","content":text},"parent_tool_use_id":null,"session_id":""}),
    )
}

/// Hand over what the owner said since. Each message is counted and recorded
/// before it leaves.
fn claude_post(
    s: &mut Session,
    c: &mut Client,
    out: &mut Vec<Letter>,
    desk: &mut dyn Desk,
) -> Result<bool> {
    let letters = desk.waiting()?;
    let any = !letters.is_empty();
    for letter in letters {
        s.admit(Origin::ClaudeCode)?;
        desk.sent(letter.seq)?;
        claude_say(c, s, &letter.text)?;
        out.push(letter);
    }
    Ok(any)
}

fn claude_work(
    s: &mut Session,
    c: &mut Client,
    opening: &Opening,
    desk: &mut dyn Desk,
    account: &crate::claude::Account,
) -> Result<()> {
    let tools = desk.tools();
    c.send(
        s,
        json!({"type":"control_request","request_id":"open","request":{"subtype":"initialize","hooks":null}}),
    )?;
    let (mut started, mut ready, mut working) = (false, false, false);
    let mut out: Vec<Letter> = vec![];
    // The passage being written, while the client is in a text block.
    let mut passage: Option<String> = None;
    let mut heard = Instant::now();
    let mut ended: Option<Instant> = None;
    loop {
        if working {
            claude_post(s, c, &mut out, desk)?;
        }
        let Some(msg) = c.poll(s)? else {
            if ended.is_some_and(|at| at.elapsed() > GRACE) {
                // It took the last message and never began with it. Whether
                // it read it is not known, and the record says only "sent".
                return Ok(());
            }
            if heard.elapsed() > SILENCE {
                return Err(SILENT.into());
            }
            continue;
        };
        heard = Instant::now();
        let event = &msg["event"];
        match (msg["type"].as_str(), msg["subtype"].as_str()) {
            (Some("control_response"), _) if !started => {
                if msg["response"]["request_id"] != "open"
                    || msg["response"]["subtype"] != "success"
                {
                    return Err("Claude Code did not start a conversation. Update it.".into());
                }
                // Do not send to a different sign-in after starting the client.
                if crate::claude::check_account(true)? != *account {
                    return Err(
                        "Claude account changed. Verify /usage again. No prompt sent.".into(),
                    );
                }
                s.admit(Origin::ClaudeCode)?;
                for seq in &opening.letters {
                    desk.sent(*seq)?;
                }
                claude_say(c, s, opening.text)?;
                started = true;
                working = true;
            }
            (Some("control_request"), _) => {
                let request = &msg["request"];
                if request["subtype"] != "mcp_message" || request["server_name"] != SERVER {
                    return Err("Claude Code requested an action".into());
                }
                let call = &request["message"];
                let (params, id) = (&call["params"], call.get("id"));
                let answer = match call["method"].as_str().unwrap_or_default() {
                    "initialize" => Ok(
                        json!({"protocolVersion":params["protocolVersion"],"capabilities":{"tools":{}},"serverInfo":{"name":SERVER,"version":"1"}}),
                    ),
                    "tools/list" => Ok(json!({"tools":tools})),
                    "tools/call" => {
                        let name = params["name"].as_str().unwrap_or_default();
                        let (ok, text) = desk.call(name, &params["arguments"]);
                        // Whatever the owner said meanwhile goes first, so the
                        // agent reads it together with this result.
                        claude_post(s, c, &mut out, desk)?;
                        Ok(json!({"content":[{"type":"text","text":text}],"isError":!ok}))
                    }
                    "ping" => Ok(json!({})),
                    _ if id.is_none() => Ok(json!({})),
                    _ => Err(json!({"code":-32601,"message":"Not supported"})),
                };
                let mut reply = json!({"jsonrpc":"2.0"});
                if let Some(id) = id {
                    reply["id"] = id.clone();
                }
                match answer {
                    Ok(result) => reply["result"] = result,
                    Err(error) => reply["error"] = error,
                }
                c.send(
                    s,
                    json!({"type":"control_response","response":{"subtype":"success","request_id":msg["request_id"],"response":{"mcp_response":reply}}}),
                )?;
                // The time a step took is not the client's silence.
                heard = Instant::now();
            }
            (Some("rate_limit_event"), _) => claude_limits(s, &msg["rate_limit_info"])?,
            (Some("system"), Some("init")) => {
                let own = |v: &Value| {
                    v.as_str().is_some_and(|name| {
                        name.strip_prefix(PREFIX)
                            .is_some_and(|name| tools.iter().any(|t| t["name"] == name))
                    })
                };
                let servers = msg["mcp_servers"].as_array();
                if !msg["tools"]
                    .as_array()
                    .is_some_and(|t| t.len() == tools.len() && t.iter().all(own))
                    || !servers.is_some_and(|all| all.len() == 1 && all[0]["name"] == SERVER)
                    || msg["apiKeySource"] != "none"
                {
                    return Err(
                        "Claude Code requires a subscription and only Formation's tools".into(),
                    );
                }
                ready = true;
                ended = None;
            }
            (Some("user"), _) if msg["isReplay"] == true => {
                taken(&mut out, &words(&msg["message"]["content"]), desk)?;
            }
            (Some("stream_event"), _) if !ready => {
                return Err("Claude Code answered before it was ready".into());
            }
            (Some("stream_event"), _) => match event["type"].as_str() {
                Some("message_start") => {
                    let message = &event["message"];
                    if opening.model != "Claude Code default" && message["model"] != opening.model {
                        return Err("Claude returned a different model. Check usage.".into());
                    }
                    s.identify(&message["model"])?;
                    for seq in &opening.letters {
                        desk.read(*seq)?;
                    }
                    ended = None;
                    let usage = &message["usage"];
                    for key in [
                        "input_tokens",
                        "cache_read_input_tokens",
                        "cache_creation_input_tokens",
                    ] {
                        add(&mut s.receipt.input, &usage[key]);
                    }
                    add(&mut s.receipt.cached, &usage["cache_read_input_tokens"]);
                }
                Some("message_delta") => {
                    add(&mut s.receipt.output, &event["usage"]["output_tokens"]);
                }
                Some("content_block_start") => {
                    let block = &event["content_block"];
                    passage = match block["type"].as_str() {
                        Some("text") => Some(String::new()),
                        Some("thinking" | "redacted_thinking") => None,
                        Some("tool_use")
                            if block["name"]
                                .as_str()
                                .is_some_and(|n| n.starts_with(PREFIX)) =>
                        {
                            None
                        }
                        _ => return Err("Claude Code requested an action".into()),
                    };
                }
                Some("content_block_delta") if event["delta"]["type"] == "text_delta" => {
                    let more = event["delta"]["text"]
                        .as_str()
                        .ok_or("Invalid Claude text")?;
                    if let Some(passage) = &mut passage {
                        passage.push_str(more);
                        desk.typing(more);
                    }
                }
                Some("content_block_stop") => {
                    if let Some(passage) = passage.take() {
                        desk.said(&passage)?;
                    }
                }
                _ => {}
            },
            (Some("result"), Some("error_max_turns")) => {
                return Err("It reached the most steps one message may take.".into());
            }
            (Some("result"), subtype) => {
                if subtype != Some("success") || msg["is_error"] != false {
                    return Err("Claude Code did not finish. Check plan, login and limits.".into());
                }
                let more = claude_post(s, c, &mut out, desk)?;
                if !more && out.is_empty() {
                    return Ok(());
                }
                ended = Some(Instant::now());
            }
            _ => {}
        }
    }
}

fn codex(s: &mut Session, opening: &Opening, desk: &mut dyn Desk) -> Result<()> {
    let reserve = s.reserve(Origin::Codex, Some(opening.text))?;
    let (mut c, work) = codex_client(s)?;
    c.rpc(
        s,
        1,
        "initialize",
        json!({"clientInfo":{"name":"formation","title":"Formation","version":"0.1.0"},"capabilities":{"experimentalApi":true}}),
    )?;
    c.send(s, json!({"method":"initialized","params":{}}))?;
    let plan = codex_allowance(s, &mut c, reserve, true)?;
    let tools: Vec<Value> = desk
        .tools()
        .into_iter()
        .map(|mut t| {
            t["type"] = json!("function");
            t
        })
        .collect();
    let params = json!({"ephemeral":true,"modelProvider":"openai","cwd":work.0,"sandbox":"read-only",
        "approvalPolicy":"never","environments":[],"dynamicTools":tools,
        "developerInstructions":opening.rules});
    let thread = codex_thread(s, &mut c, opening.model, plan.room, params)?;
    let mut turn = String::new();
    let done = codex_work(
        s,
        &mut c,
        opening,
        desk,
        (&thread["id"], reserve),
        &mut turn,
    );
    if done.is_err() && s.stop.load(Ordering::Acquire) && !turn.is_empty() {
        c.wind_down(
            &json!({"id":9999,"method":"turn/interrupt","params":{"threadId":thread["id"],"turnId":turn}}),
            |m| m["method"] == "turn/completed",
        );
    }
    done
}

/// Stop when the plan has nothing left to give, or credits could pay instead.
fn codex_limits(s: &Session, limits: &Value, reserve: u8) -> Result<()> {
    if limits["limitId"].as_str().is_some_and(|id| id != "codex") {
        return Ok(());
    }
    let used = ["primary", "secondary"]
        .iter()
        .filter_map(|key| limits[key]["usedPercent"].as_u64())
        .max();
    if let Some(used) = used.and_then(|n| u8::try_from(n).ok()) {
        s.allowance.set(s.allowance.get().max(Some(used)));
    }
    if !limits["rateLimitReachedType"].is_null()
        || limits["spendControlReached"] == true
        || limits["credits"]["hasCredits"] == true
        || limits["credits"]["unlimited"] == true
        || used.is_some_and(|n| n + u64::from(reserve) >= 100)
    {
        return Err(
            "Codex reported a limit, credits or the configured reserve. Stopped. Check usage."
                .into(),
        );
    }
    Ok(())
}

fn codex_work(
    s: &mut Session,
    c: &mut Client,
    opening: &Opening,
    desk: &mut dyn Desk,
    (thread, reserve): (&Value, u8),
    turn: &mut String,
) -> Result<()> {
    let input = |text: &str| json!([{"type":"text","text":text}]);
    s.admit(Origin::Codex)?;
    for seq in &opening.letters {
        desk.sent(*seq)?;
    }
    let mut id = 100u64;
    c.send(
        s,
        json!({"id":id,"method":"turn/start","params":{"threadId":thread,"input":input(opening.text)}}),
    )?;
    let (mut working, mut read) = (true, false);
    // The request that starts a turn, and messages handed to a running one.
    let mut starting = Some(id);
    let mut steering: Vec<(u64, Letter)> = vec![];
    let mut out: Vec<Letter> = vec![];
    // The client refused one, so nothing more goes into this turn.
    let mut hold = false;
    let mut heard = Instant::now();
    loop {
        if working && !hold && !turn.is_empty() {
            for letter in desk.waiting()? {
                s.admit(Origin::Codex)?;
                desk.sent(letter.seq)?;
                id += 1;
                c.send(
                    s,
                    json!({"id":id,"method":"turn/steer","params":{"threadId":thread,"expectedTurnId":*turn,"input":input(&letter.text)}}),
                )?;
                steering.push((id, letter));
            }
        }
        if !working && steering.is_empty() {
            // Everything was answered, unless the owner said more meanwhile.
            let letters = desk.waiting()?;
            if letters.is_empty() {
                return Ok(());
            }
            s.admit(Origin::Codex)?;
            for letter in &letters {
                desk.sent(letter.seq)?;
            }
            let text: Vec<_> = letters.iter().map(|l| l.text.as_str()).collect();
            id += 1;
            turn.clear();
            c.send(
                s,
                json!({"id":id,"method":"turn/start","params":{"threadId":thread,"input":input(&text.join("\n\n"))}}),
            )?;
            out.extend(letters);
            (working, hold, starting) = (true, false, Some(id));
        }
        let Some(msg) = c.poll(s)? else {
            if heard.elapsed() > SILENCE {
                return Err(SILENT.into());
            }
            continue;
        };
        heard = Instant::now();
        let p = &msg["params"];
        let method = msg["method"].as_str().unwrap_or_default();
        if let Some(key) = msg.get("id").filter(|_| method.is_empty()) {
            let failed = msg.get("error").is_some();
            if starting.is_some_and(|id| *key == id) {
                if failed {
                    return Err("Codex declined the request. Check sign-in and quota.".into());
                }
                *turn = msg["result"]["turn"]["id"]
                    .as_str()
                    .ok_or("Missing Codex turn")?
                    .to_owned();
                starting = None;
            } else if let Some(at) = steering.iter().position(|(id, _)| *key == *id) {
                let (_, letter) = steering.remove(at);
                if failed {
                    // The turn had just ended. It goes with the next one.
                    desk.refused(letter.seq)?;
                    hold = true;
                } else if !letter.text.is_empty() {
                    out.push(letter);
                }
            }
            continue;
        }
        if p.get("threadId").is_some() && p["threadId"] != *thread {
            continue;
        }
        if let Some(key) = msg.get("id") {
            if method != "item/tool/call" {
                return Err("Codex requested an action".into());
            }
            let (ok, text) = desk.call(p["tool"].as_str().unwrap_or_default(), &p["arguments"]);
            c.send(
                s,
                json!({"id":key,"result":{"success":ok,"contentItems":[{"type":"inputText","text":text}]}}),
            )?;
            heard = Instant::now();
            continue;
        }
        let item = &p["item"];
        match method {
            "item/started" | "item/completed" => match item["type"].as_str() {
                Some("userMessage") => {
                    // It can be read before the answer that it was accepted.
                    let text = words(&item["content"]);
                    for (_, letter) in &mut steering {
                        if !letter.text.is_empty() && text.contains(letter.text.as_str()) {
                            desk.read(letter.seq)?;
                            letter.text.clear();
                        }
                    }
                    taken(&mut out, &text, desk)?;
                }
                Some("reasoning" | "dynamicToolCall" | "contextCompaction" | "agentMessage") => {
                    if !read {
                        for seq in &opening.letters {
                            desk.read(*seq)?;
                        }
                        read = true;
                    }
                    if item["type"] == "agentMessage" && method == "item/completed" {
                        desk.said(item["text"].as_str().ok_or("Invalid Codex text")?)?;
                    }
                }
                _ => return Err("Codex used something other than Formation's tools".into()),
            },
            "item/agentMessage/delta" => {
                desk.typing(p["delta"].as_str().ok_or("Invalid Codex text")?);
            }
            "thread/tokenUsage/updated" => {
                let total = &p["tokenUsage"]["total"];
                s.receipt.input = total["inputTokens"].as_u64();
                s.receipt.cached = total["cachedInputTokens"].as_u64();
                s.receipt.output = total["outputTokens"].as_u64();
            }
            "account/rateLimits/updated" => codex_limits(s, &p["rateLimits"], reserve)?,
            "account/updated" => {
                return Err("The Codex account changed while it worked. Check usage.".into());
            }
            "turn/completed" if starting.is_none() && p["turn"]["id"] == turn.as_str() => {
                if p["turn"]["status"] != "completed" {
                    return Err("Codex did not complete the answer".into());
                }
                working = false;
            }
            "error" if p["willRetry"] != true => {
                return Err("Codex stream failed. Check quota and connection.".into());
            }
            _ => {}
        }
    }
}
