//! Read-only Grok Build 2.0.15 adapter. A process exists for one check.
//! Never capture native stderr, log stdout, enumerate agents or read sessions.
use super::{kit::valid_hex, now};
use crate::{
    environment::{AgentStatus, Check, ExtraUsage, PayMode, Plan, State},
    snapshot::hash,
};
use serde::Deserialize;
use serde_json::Value;
use std::{
    io::Read,
    path::PathBuf,
    process::{Command, Stdio},
    sync::mpsc,
    time::{Duration, Instant},
};

const CLI: &str = "/run/current-system/sw/bin/grok";
const LIMIT: usize = 64 * 1024;
type Reading<T> = Result<T, State>;

pub struct Proof {
    pub check: Check,
    pub account: Option<String>,
}

pub trait Provider {
    fn check(&self, salt: &str) -> Proof;
    fn observe(&self, salt: &str, account: &str, agent: &str) -> AgentStatus;
}

pub struct Grok;

// The NixOS launcher carries its own Node with an FHS interpreter path.
// Only the native client can use its profile. No user home, repository,
// desktop bus, other client profile or host daemon socket is supplied.
fn command() -> Reading<Command> {
    let (Some(bwrap), Some(loader), Some(libs), Some(shell)) = (
        option_env!("FORMATION_GROK_BWRAP"),
        option_env!("FORMATION_GROK_LD"),
        option_env!("FORMATION_GROK_LIBS"),
        option_env!("FORMATION_GROK_SHELL"),
    ) else {
        return Ok(Command::new(CLI));
    };
    let home = PathBuf::from(std::env::var_os("HOME").ok_or(State::Identity)?);
    let profile = home.join(".grok");
    if !home.is_absolute() || profile.is_symlink() {
        return Err(State::Identity);
    }
    if !profile.is_dir() {
        return Err(State::SignedOut);
    }
    let mut cmd = Command::new(bwrap);
    cmd.args([
        "--die-with-parent",
        "--new-session",
        "--unshare-pid",
        "--unshare-ipc",
        "--unshare-uts",
        "--ro-bind",
        "/nix/store",
        "/nix/store",
        "--proc",
        "/proc",
        "--dev",
        "/dev",
        "--tmpfs",
        "/tmp",
        "--clearenv",
        "--ro-bind",
        CLI,
        CLI,
        "--ro-bind",
        shell,
        "/bin/sh",
        "--ro-bind",
        loader,
        "/lib64/ld-linux-x86-64.so.2",
        "--setenv",
        "LD_LIBRARY_PATH",
        libs,
        "--setenv",
        "HOME",
        "/profile",
        "--setenv",
        "PATH",
        "/run/current-system/sw/bin",
        "--setenv",
        "LANG",
        "C.UTF-8",
        "--setenv",
        "TERM",
        "dumb",
        "--setenv",
        "NO_COLOR",
        "1",
        "--setenv",
        "GROK_AGENT_HOST_SOCKET",
        "/tmp/formation.sock",
        "--setenv",
        "GROK_AGENT_HOST_EXECUTE_WORKFLOWS",
        "0",
        "--dir",
        "/profile",
        "--bind",
    ])
    .arg(profile)
    .arg("/profile/.grok");
    for path in [
        "/etc/resolv.conf",
        "/etc/hosts",
        "/etc/nsswitch.conf",
        "/etc/ssl/certs/ca-bundle.crt",
        "/etc/ssl/certs/ca-certificates.crt",
    ] {
        cmd.args(["--ro-bind-try", path, path]);
    }
    cmd.args(["--chdir", "/", "--", CLI]);
    Ok(cmd)
}

fn native(args: &[&str]) -> Reading<Vec<u8>> {
    if !std::path::Path::new(CLI).is_file() {
        return Err(State::Missing);
    }
    let mut cmd = command()?;
    cmd.args(args)
        .env_clear()
        .current_dir("/")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .env("PATH", "/run/current-system/sw/bin")
        .env("LANG", "C.UTF-8")
        .env("NO_COLOR", "1")
        .env("TERM", "dumb");
    for key in [
        "HOME",
        "XDG_RUNTIME_DIR",
        "DBUS_SESSION_BUS_ADDRESS",
        "XDG_CONFIG_HOME",
        "XDG_DATA_HOME",
        "XDG_STATE_HOME",
    ] {
        if let Some(s) = std::env::var_os(key) {
            cmd.env(key, s);
        }
    }
    let mut child = cmd.spawn().map_err(|_| State::Missing)?;
    let stdout = child.stdout.take().unwrap();
    let (tx, rx) = mpsc::sync_channel(1);
    std::thread::spawn(move || {
        let mut buf = Vec::new();
        if stdout
            .take((LIMIT + 1) as u64)
            .read_to_end(&mut buf)
            .is_ok()
            && buf.len() <= LIMIT
        {
            let _ = tx.send(buf);
        }
    });
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => {
                return rx
                    .recv_timeout(Duration::from_millis(500))
                    .map_err(|_| State::Unavailable);
            }
            Ok(None) if Instant::now() < end => std::thread::sleep(Duration::from_millis(25)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(State::Unavailable);
            }
        }
    }
}

fn version() -> Reading<()> {
    let output = native(&["--version"])?;
    if output.starts_with(b"grok 2.0.15 ") {
        Ok(())
    } else {
        Err(State::Unsupported)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct SignIn {
    status: String,
    #[serde(rename = "message")]
    _message: Option<serde::de::IgnoredAny>,
    is_authenticated: bool,
    // Public presence flags only. Never ask for either credential.
    has_access_token: Option<bool>,
    #[serde(rename = "hasRefreshToken")]
    _has_refresh_token: Option<bool>,
    email: Option<String>,
    user_id: Option<Value>,
    user_info: Option<UserInfo>,
    auth_type: Option<String>,
    auth_method: Option<String>,
    team_id: Option<Value>,
    api_key: Option<serde::de::IgnoredAny>,
    using_api_key: Option<bool>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct UserInfo {
    user_id: Value,
    #[serde(rename = "email")]
    _email: Option<serde::de::IgnoredAny>,
    #[serde(rename = "firstName")]
    _first_name: Option<serde::de::IgnoredAny>,
    #[serde(rename = "lastName")]
    _last_name: Option<serde::de::IgnoredAny>,
    #[serde(rename = "createdAt")]
    _created_at: Option<serde::de::IgnoredAny>,
}

fn account(salt: &str) -> Reading<String> {
    let raw = native(&["whoami", "--format", "json"])?;
    sign_in(salt, &raw)
}

fn sign_in(salt: &str, raw: &[u8]) -> Reading<String> {
    let data: SignIn = serde_json::from_slice(raw).map_err(|_| State::Identity)?;
    if !data.is_authenticated || data.status == "unauthenticated" {
        return Err(State::SignedOut);
    }
    if !matches!(data.status.as_str(), "authenticated" | "ok")
        || data.has_access_token == Some(false)
    {
        return Err(State::Identity);
    }
    if data.team_id.is_some()
        || data.api_key.is_some()
        || data.using_api_key == Some(true)
        || [data.auth_method, data.auth_type]
            .iter()
            .flatten()
            .any(|s| !matches!(s.as_str(), "oauth" | "subscription" | "cursor" | "browser"))
    {
        return Err(State::Subscription);
    }
    let id = if let Some(profile) = data.user_info {
        if data.user_id.is_some() || data.email.is_some() {
            return Err(State::Identity);
        }
        Some(profile.user_id)
    } else {
        data.user_id
    };
    let identity = match id {
        Some(Value::String(id)) if !id.trim().is_empty() => id,
        Some(Value::Number(id)) if id.is_u64() => id.to_string(),
        None => data
            .email
            .filter(|s| s.contains('@'))
            .ok_or(State::Identity)?,
        _ => return Err(State::Identity),
    };
    // A per-run match tag is private to the ledger. No stable cross-run ID.
    Ok(hash(format!("grok\0{salt}\0{identity}").as_bytes()))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Payment {
    mode: String,
    used_cents: u64,
    limit_cents: Option<u64>,
}

// Fields seen in public usage examples plus explicit veto signals. Reject
// extra fields until reviewed. Absence of top-up or balance data never proves
// that they're off. Both still require a separate observed dashboard check.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Usage {
    status: String,
    plan: String,
    period: String,
    used_percent: f64,
    resets_at: String,
    pay_as_you_go: Option<Payment>,
    partial_failure: Option<Value>,
    prepaid_balance_cents: Option<u64>,
    additional_usage_credits_cents: Option<u64>,
    auto_top_up_enabled: Option<bool>,
    on_demand_enabled: Option<bool>,
}

fn expiry(raw: &str) -> Option<i64> {
    let utc = raw.strip_suffix('Z')?;
    let (clock, ms) = utc.split_once('.').unwrap_or((utc, "0"));
    if clock.len() != 19 || !(1..=9).contains(&ms.len()) || !ms.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let db = rusqlite::Connection::open_in_memory().ok()?;
    db.query_row(
        "SELECT unixepoch(?1) WHERE strftime('%Y-%m-%dT%H:%M:%S',?1,'+0 seconds')=?1",
        [clock],
        |r| r.get(0),
    )
    .ok()
}

fn usage(raw: &[u8], check: &mut Check) -> Reading<()> {
    let u: Usage = serde_json::from_slice(raw).map_err(|_| State::Incomplete)?;
    if u.status != "ok"
        || u.partial_failure.is_some()
        || !u.used_percent.is_finite()
        || u.used_percent < 0.0
    {
        return Err(State::Incomplete);
    }
    check.plan = Some(match (u.period.as_str(), u.plan.as_str()) {
        ("weekly", "Premium") => Plan::Premium,
        ("weekly", "Super") => Plan::Super,
        ("weekly", "Ultra") => Plan::Ultra,
        _ => return Err(State::Plan),
    });
    let reset = expiry(&u.resets_at).ok_or(State::Incomplete)?;
    if reset <= check.at || reset > check.at + 7 * 86400 + 60 {
        return Err(State::Expired);
    }
    check.reset_at = Some(reset);
    check.remaining_percent = Some((100.0 - u.used_percent).max(0.).floor() as u8);
    check.remaining_basis_points = Some(((100.0 - u.used_percent).max(0.) * 100.).round() as u16);
    let credit_balance = match (u.prepaid_balance_cents, u.additional_usage_credits_cents) {
        (Some(0), Some(0)) => Some(false),
        (Some(1..), _) | (_, Some(1..)) => Some(true),
        _ => None,
    };
    check.extras = u.pay_as_you_go.as_ref().map(|p| ExtraUsage {
        mode: match p.mode.as_str() {
            "off" | "disabled" => PayMode::Off,
            "unlimited" => PayMode::Unlimited,
            "limited" => PayMode::Limited,
            _ => PayMode::Unknown,
        },
        paid_use: p.used_cents > 0,
        credit_balance,
        auto_top_up: u.auto_top_up_enabled,
        on_demand: u.on_demand_enabled,
    });
    if u.used_percent >= 100.0 {
        return Err(State::Quota);
    }
    if credit_balance == Some(true) {
        return Err(State::Credits);
    }
    let p = u.pay_as_you_go.ok_or(State::Extras)?;
    if p.used_cents > 0 {
        return Err(State::Credits);
    }
    if p.limit_cents.unwrap_or(0) > 0
        || u.auto_top_up_enabled == Some(true)
        || u.on_demand_enabled == Some(true)
    {
        return Err(State::Extras);
    }
    match p.mode.as_str() {
        "disabled" | "off" => Ok(()),
        "unlimited" => Err(State::Unlimited),
        _ => Err(State::Extras),
    }
}

pub fn valid_agent(candidate: &str) -> bool {
    let Some(id) = candidate.strip_prefix("bc-") else {
        return false;
    };
    id.len() == 36
        && [8, 13, 18, 23].iter().all(|&i| id.as_bytes()[i] == b'-')
        && valid_hex(&id.replace('-', ""), 32)
}

fn metadata(raw: &[u8], expected: &str) -> AgentStatus {
    let Ok(data) = serde_json::from_slice::<Value>(raw) else {
        return AgentStatus::Unknown;
    };
    if data["id"] != expected
        || data.get("platform").is_some_and(|v| v != "macos")
        || data
            .get("model")
            .is_some_and(|v| v != "grok-4.7" && v != "Grok 4.7")
        || [
            data.get("repository"),
            data.pointer("/source/repository"),
            data.get("repositoryUrl"),
        ]
        .into_iter()
        .flatten()
        .any(|v| !v.is_null() && v != "")
        || data
            .get("repositories")
            .is_some_and(|v| !v.as_array().is_some_and(Vec::is_empty))
    {
        return AgentStatus::Mismatch;
    }
    // Agent metadata is not execution state, platform proof, shutdown or a bill.
    match data["status"].as_str() {
        Some("ACTIVE" | "RUNNING") => AgentStatus::Active,
        Some("CREATING" | "PENDING") => AgentStatus::Creating,
        Some(
            "INACTIVE" | "ARCHIVED" | "DELETED" | "CANCELLED" | "STOPPED" | "FINISHED" | "ERROR",
        ) => AgentStatus::Inactive,
        _ => AgentStatus::Unknown,
    }
}

impl Provider for Grok {
    fn check(&self, salt: &str) -> Proof {
        let mut check = Check {
            state: State::Unavailable,
            at: now(),
            plan: None,
            remaining_percent: None,
            remaining_basis_points: None,
            extras: None,
            reset_at: None,
        };
        let reading = (|| {
            version()?;
            let identity = account(salt)?;
            let raw = native(&["usage", "--json"])?;
            if account(salt)? != identity {
                return Err(State::Changed);
            }
            usage(&raw, &mut check)?;
            Ok(identity)
        })();
        match reading {
            Ok(id) => {
                check.state = State::NeedsOwner;
                Proof {
                    check,
                    account: Some(id),
                }
            }
            Err(reason) => {
                check.state = reason;
                Proof {
                    check,
                    account: None,
                }
            }
        }
    }

    fn observe(&self, salt: &str, binding: &str, agent: &str) -> AgentStatus {
        if !valid_agent(agent) || version().is_err() || account(salt).as_deref() != Ok(binding) {
            return AgentStatus::Unknown;
        }
        let Ok(raw) = native(&["cloud", "get", "--format", "json", agent]) else {
            return AgentStatus::Unknown;
        };
        if account(salt).as_deref() != Ok(binding) {
            return AgentStatus::Unknown;
        }
        metadata(&raw, agent)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn allowed() -> Value {
        json!({"status":"ok","plan":"Premium","period":"weekly","usedPercent":17.2,
         "resetsAt":"2026-12-29T11:33:00Z","partialFailure":null,
         "payAsYouGo":{"mode":"disabled","usedCents":0}})
    }
    fn check(value: &Value) -> Reading<Check> {
        let mut c = Check {
            state: State::Unavailable,
            at: expiry("2026-12-23T00:00:00Z").unwrap(),
            plan: None,
            remaining_percent: None,
            remaining_basis_points: None,
            extras: None,
            reset_at: None,
        };
        usage(&serde_json::to_vec(value).unwrap(), &mut c)?;
        Ok(c)
    }
    #[test]
    fn unrecognized_identity_fields_cannot_grant_access() {
        let signed_out = json!({"status":"unauthenticated","isAuthenticated":false,
          "hasAccessToken":false,"hasRefreshToken":false,"message":"sign in"});
        assert_eq!(
            sign_in("a", signed_out.to_string().as_bytes()),
            Err(State::SignedOut)
        );
        let personal = json!({"status":"authenticated","isAuthenticated":true,"userId":"fixture"});
        let raw = personal.to_string();
        let tag = sign_in("a", raw.as_bytes()).unwrap();
        assert_ne!(tag, sign_in("b", raw.as_bytes()).unwrap());
        for (field, bad) in [
            ("teamId", json!(2)),
            ("isOrganization", json!(true)),
            ("apiKey", json!("unused")),
            ("authMethod", json!("apiKey")),
            ("usingApiKey", json!(true)),
            ("hasAccessToken", json!(false)),
            ("userId", json!("  ")),
        ] {
            let mut data = personal.clone();
            data[field] = bad;
            assert!(
                sign_in("a", data.to_string().as_bytes()).is_err(),
                "{field}"
            );
        }
    }
    #[test]
    fn limits_conservative_and_partial_failures_block() {
        let c = check(&allowed()).unwrap();
        assert_eq!(c.remaining_percent, Some(82));
        assert_eq!(c.plan, Some(Plan::Premium));
        let mut nearly_empty = allowed();
        nearly_empty["usedPercent"] = json!(99.9);
        assert_eq!(check(&nearly_empty).unwrap().remaining_percent, Some(0));
        for (field, bad) in [
            ("status", json!("degraded")),
            ("partialFailure", json!("network")),
            ("plan", json!("Plus")),
            ("plan", json!("Pro+")),
            ("plan", json!("Team Premium")),
            ("period", json!("monthly")),
            ("usedPercent", json!(100)),
            ("usedPercent", json!(-1)),
            ("usedPercent", json!(null)),
            ("usedPercent", json!("0")),
            ("resetsAt", json!("2026-12-22T11:33:00Z")),
            ("resetsAt", json!("2027-01-01T00:00:00Z")),
            ("resetsAt", json!("unavailable")),
            ("unqualified", json!(true)),
        ] {
            let mut v = allowed();
            v[field] = bad;
            assert!(check(&v).is_err(), "{field}");
        }
        assert!(expiry("2026-02-29T11:33:00Z").is_none());
        assert!(expiry("2028-02-29T11:33:00.123Z").is_some());
    }

    #[test]
    fn neither_a_cap_nor_available_quota_proves_no_spend() {
        for py in [
            json!(null),
            json!({"mode":"unlimited","usedCents":0}),
            json!({"mode":"disabled"}),
            json!({"mode":"disabled","usedCents":1}),
            json!({"mode":"limited","limitCents":0,"usedCents":0}),
            json!({"mode":"disabled","limitCents":300,"usedCents":0}),
            json!({"mode":"unknown","usedCents":0}),
        ] {
            let mut v = allowed();
            v["payAsYouGo"] = py;
            assert!(check(&v).is_err());
        }
        for (key, value) in [
            ("autoTopUpEnabled", json!(true)),
            ("onDemandEnabled", json!(true)),
            ("additionalUsageCreditsCents", json!(1)),
            ("prepaidBalanceCents", json!(1)),
            ("onDemandEnabled", json!(0)),
            ("prepaidBalanceCents", json!(-1)),
        ] {
            let mut v = allowed();
            v[key] = value;
            assert!(check(&v).is_err(), "{key}");
        }
    }

    #[test]
    fn only_explicit_agent_metadata_no_other_repo_or_route() {
        let id = "bc-00000000-0000-0000-0000-000000000001";
        assert!(valid_agent(id));
        for invalid in [
            "",
            "--help",
            "../other",
            "bc-XYZ",
            "bc-00000000-0000-0000-0000-000000000001 ",
            "bc-00000000-0000-0000-0000-00000000000x",
        ] {
            assert!(!valid_agent(invalid));
        }
        let good = json!({"id":id,"status":"ACTIVE","platform":"macos","model":"grok-4.7"});
        assert_eq!(
            metadata(good.to_string().as_bytes(), id),
            AgentStatus::Active
        );
        for (key, bad) in [
            ("id", json!("other")),
            ("platform", json!("ubuntu")),
            ("model", json!("auto")),
            ("repository", json!("private")),
            ("source", json!({"repository":"private"})),
            ("repositories", json!(["private"])),
        ] {
            let mut v = good.clone();
            v[key] = bad;
            assert_eq!(
                metadata(v.to_string().as_bytes(), id),
                AgentStatus::Mismatch
            );
        }
        assert_eq!(metadata(b"not-json", id), AgentStatus::Unknown);
    }
}
