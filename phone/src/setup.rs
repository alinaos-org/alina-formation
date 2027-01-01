//! The owner's side on this computer: turn the page on and off, pair and
//! forget devices, and choose how devices reach it. `formation phone` asks
//! the owner first and then sends one of these requests.
use crate::{
    Res, qr,
    store::{self, State},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    env, fs,
    io::{Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

const SERVICE: &str = "formation-phone.service";
const MARK: &str = "# Written by Formation. Turn it off with 'formation phone off'.";
const SYNTHETIC: &str = "FORMATION_SYNTHETIC_SERVICES";
const PROGRAMS: [&str; 3] = ["/run/current-system/sw/bin", "/usr/bin", "/bin"];

#[derive(Deserialize)]
#[serde(tag = "do", rename_all = "snake_case", deny_unknown_fields)]
pub enum Ask {
    Status,
    /// Start the page now and with every sign-in.
    On {
        #[serde(default)]
        port: Option<u16>,
    },
    /// Stop it, close what Tailscale opened for it, and forget every device.
    Off,
    Pair {
        #[serde(default)]
        read_only: bool,
    },
    Forget {
        device: String,
    },
    /// An HTTPS address of the owner's own that leads here. Empty for none.
    Address {
        address: String,
    },
    /// What Tailscale could offer. Changes nothing.
    Tailscale,
    /// Let the owner's own tailnet reach the page over HTTPS.
    OpenTailscale,
    CloseTailscale,
}

#[derive(Serialize)]
pub struct Paired {
    pub id: String,
    pub name: String,
    pub read_only: bool,
    pub seen: i64,
    pub alerts: bool,
}

#[derive(Default, Serialize)]
pub struct Answer {
    /// Started with every sign-in.
    pub on: bool,
    /// Something answers on the port now.
    pub running: bool,
    pub note: String,
    pub port: u16,
    pub address: String,
    pub tailscale: bool,
    pub devices: Vec<Paired>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pair: Option<Pair>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub offer: Option<Offer>,
}

#[derive(Serialize)]
pub struct Pair {
    pub code: String,
    pub minutes: i64,
    /// The address with the code after `#`, which no server is sent.
    pub link: String,
    pub qr: Vec<String>,
}

/// What Tailscale could do here.
#[derive(Serialize)]
pub struct Offer {
    pub address: String,
    /// The command it takes, for an owner whose account may not run it.
    pub command: String,
    /// It already leads here.
    pub open: bool,
}

// ---- The service.

fn folder() -> Res<PathBuf> {
    if let Some(dir) = env::var_os(SYNTHETIC) {
        return Ok(dir.into());
    }
    let config = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .ok_or("This computer names no settings folder for you.")?;
    Ok(config.join("systemd/user"))
}

fn manager(args: &[&str]) -> Res<()> {
    if let Some(dir) = env::var_os(SYNTHETIC) {
        let file = fs::File::options()
            .append(true)
            .create(true)
            .open(PathBuf::from(dir).join("asked"));
        let noted = file.and_then(|mut log| writeln!(log, "{}", args.join(" ")));
        return noted.map_err(|e| e.to_string());
    }
    let program = PROGRAMS
        .iter()
        .map(|p| Path::new(p).join("systemctl"))
        .find(|p| p.exists())
        .ok_or("This needs a service manager for your account, such as systemd. Without one, keep 'formation-phone --serve' running yourself.")?;
    // SAFETY: a plain system call that cannot fail.
    let uid = unsafe { libc::getuid() };
    let done = Command::new(program)
        .env("XDG_RUNTIME_DIR", format!("/run/user/{uid}"))
        .arg("--user")
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    match done {
        Ok(s) if s.success() => Ok(()),
        _ => Err("This computer's service manager refused. 'systemctl --user status formation-phone' says why.".into()),
    }
}

/// The name this program is installed under, which an upgrade keeps.
fn program() -> Res<PathBuf> {
    let own = env::current_exe()
        .and_then(|p| p.canonicalize())
        .map_err(|_| "This program cannot find itself.")?;
    let name = own.file_name().ok_or("This program has no name.")?;
    Ok(env::var_os("PATH")
        .into_iter()
        .flat_map(|p| env::split_paths(&p).collect::<Vec<_>>())
        .filter(|d| d.is_absolute() && !d.starts_with("/nix/store"))
        .map(|d| d.join(name))
        .find(|p| p.canonicalize().is_ok_and(|real| real == own))
        .unwrap_or(own))
}

fn word(text: &str) -> Res<String> {
    if text.chars().any(|c| c.is_control() || c == '$') {
        return Err("A folder name here holds characters a service cannot use.".into());
    }
    let text = text
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('%', "%%");
    Ok(format!("\"{text}\""))
}

fn unit(program: &Path) -> Res<String> {
    let program = program
        .to_str()
        .ok_or("This program's folder cannot be named.")?;
    let mut environment = String::new();
    for name in ["PATH", "XDG_DATA_HOME", "XDG_CONFIG_HOME"]
        .into_iter()
        .chain(crate::wb::TOOL_FOLDERS)
    {
        if let Ok(value) = env::var(name) {
            environment += &format!("Environment={}\n", word(&format!("{name}={value}"))?);
        }
    }
    // Work that a phone started goes on when the page is restarted or off, so
    // only the page itself is ended.
    Ok(format!(
        "{MARK}
[Unit]
Description=Formation: the page for your phone and browser

[Service]
ExecStart={} --serve
KillMode=process
Restart=on-failure
RestartSec=10
{environment}UMask=0077

[Install]
WantedBy=default.target
",
        word(program)?
    ))
}

/// What is installed. A file Formation did not write is never touched.
fn installed(path: &Path) -> Res<Option<String>> {
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Ok(meta) if meta.is_file() && meta.len() < 64 * 1024 => fs::read_to_string(path)
            .ok()
            .filter(|t| t.starts_with(MARK))
            .map(Some)
            .ok_or_else(|| FOREIGN.into()),
        _ => Err(FOREIGN.into()),
    }
}

const FOREIGN: &str = "Another program or your own settings already define formation-phone.service. Formation left it alone.";

fn install() -> Res<()> {
    let dir = folder()?;
    let path = dir.join(SERVICE);
    installed(&path)?;
    let text = unit(&program()?)?;
    let write = || -> std::io::Result<()> {
        fs::create_dir_all(&dir)?;
        let new = dir.join(format!(".{SERVICE}.new"));
        let _ = fs::remove_file(&new);
        let mut file = fs::File::options()
            .write(true)
            .create_new(true)
            .mode(0o644)
            .open(&new)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        fs::rename(&new, &path)
    };
    write().map_err(|_| "The service could not be saved.")?;
    let begun = manager(&["daemon-reload"])
        .and_then(|()| manager(&["enable", SERVICE]))
        // Also takes up a newer program after an upgrade.
        .and_then(|()| manager(&["restart", SERVICE]));
    if begun.is_err() {
        let _ = manager(&["disable", "--now", SERVICE]);
        let _ = fs::remove_file(&path);
        let _ = manager(&["daemon-reload"]);
    }
    begun
}

fn uninstall() -> Res<()> {
    let path = folder()?.join(SERVICE);
    if installed(&path)?.is_some() {
        manager(&["disable", "--now", SERVICE])?;
        fs::remove_file(&path).map_err(|_| "The service could not be removed.")?;
        manager(&["daemon-reload"])?;
    }
    Ok(())
}

// ---- Tailscale.

/// Run Tailscale's own command and read what it says. It never gets long,
/// because some of its commands wait for a person at a browser.
fn tailscale(args: &[&str]) -> Res<String> {
    const MISSING: &str = "Tailscale is not installed here.";
    let program = env::var_os("PATH")
        .into_iter()
        .flat_map(|p| env::split_paths(&p).collect::<Vec<_>>())
        .chain(PROGRAMS.map(PathBuf::from))
        .filter(|d| d.is_absolute())
        .map(|d| d.join("tailscale"))
        .find(|p| p.is_file())
        .ok_or(MISSING)?;
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| MISSING)?;
    let read = |pipe: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut text = vec![];
            if let Some(pipe) = pipe {
                let _ = pipe.take(4 * 1024 * 1024).read_to_end(&mut text);
            }
            String::from_utf8_lossy(&text).into_owned()
        })
    };
    let out = read(child.stdout.take().map(|p| Box::new(p) as _));
    let err = read(child.stderr.take().map(|p| Box::new(p) as _));
    let since = Instant::now();
    let ended = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.success(),
            Ok(None) if since.elapsed() < Duration::from_secs(20) => {
                std::thread::sleep(Duration::from_millis(50));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break false;
            }
        }
    };
    let (out, err) = (
        out.join().unwrap_or_default(),
        err.join().unwrap_or_default(),
    );
    if ended {
        return Ok(out);
    }
    let said: Vec<&str> = out
        .lines()
        .chain(err.lines())
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .take(6)
        .collect();
    Err(format!("Tailscale refused. {}", said.join(" ")))
}

fn json(args: &[&str]) -> Res<Value> {
    let text = tailscale(args)?;
    if text.trim().is_empty() {
        return Ok(Value::Null);
    }
    serde_json::from_str(&text).map_err(|_| "Tailscale's answer could not be read.".into())
}

fn target(port: u16) -> String {
    format!("http://127.0.0.1:{port}")
}

/// Where an HTTPS port leads in Tailscale's own settings: nowhere, here, or
/// somewhere that is not Formation's to change.
#[derive(Debug, PartialEq, Eq)]
enum Leads {
    Nowhere,
    Here,
    Elsewhere,
}

fn leads(serve: &Value, name: &str, https: u16, port: u16) -> Leads {
    let place = format!("{name}:{https}");
    // The same port can also be held by a command that runs in a terminal.
    let other = |v: &Value| !v["TCP"][https.to_string()].is_null() || !v["Web"][&place].is_null();
    let elsewhere = serve["Foreground"]
        .as_object()
        .is_some_and(|all| all.values().any(other));
    if elsewhere || serve["AllowFunnel"][&place].as_bool() == Some(true) {
        return Leads::Elsewhere;
    }
    if !other(serve) {
        return Leads::Nowhere;
    }
    let handlers = serve["Web"][&place]["Handlers"].as_object();
    let here = handlers.is_some_and(|h| {
        h.len() == 1
            && h.get("/")
                .is_some_and(|r| r["Proxy"] == target(port).as_str())
    });
    if here { Leads::Here } else { Leads::Elsewhere }
}

/// This computer's name in the tailnet, and its serving settings.
fn tailnet() -> Res<(String, Value)> {
    let status = json(&["status", "--json"])?;
    if status["BackendState"] != "Running" {
        return Err("Tailscale is not connected here.".into());
    }
    let name = status["Self"]["DNSName"]
        .as_str()
        .unwrap_or_default()
        .trim_end_matches('.')
        .to_owned();
    let certified = status["CertDomains"]
        .as_array()
        .is_some_and(|all| all.iter().any(|d| *d == name.as_str()));
    if name.is_empty() || !certified {
        return Err("Your tailnet has no HTTPS certificates yet. Turn on MagicDNS and HTTPS certificates on the DNS page of Tailscale's admin console.".into());
    }
    Ok((name, json(&["serve", "status", "--json"])?))
}

/// The port to use: one that leads here already, or the first free one.
fn offer(port: u16) -> Res<(Offer, u16)> {
    let (name, serve) = tailnet()?;
    let all: Vec<(u16, Leads)> = (port..=port.saturating_add(9))
        .map(|p| (p, leads(&serve, &name, p, port)))
        .collect();
    let (https, found) = all
        .iter()
        .find(|(_, l)| *l == Leads::Here)
        .or_else(|| all.iter().find(|(_, l)| *l == Leads::Nowhere))
        .ok_or("Tailscale already uses every port Formation could take.")?;
    let offer = Offer {
        address: format!("https://{name}:{https}"),
        command: format!("tailscale serve --bg --https={https} {}", target(port)),
        open: *found == Leads::Here,
    };
    Ok((offer, *https))
}

fn open_tailscale() -> Res<()> {
    let port = store::read()?.port;
    let (found, https) = offer(port)?;
    if !found.open {
        let flag = format!("--https={https}");
        tailscale(&["serve", "--bg", &flag, &target(port)])?;
        if !offer(port)?.0.open {
            return Err("Tailscale did not open the page.".into());
        }
    }
    store::change(|s| {
        (s.address, s.tailscale) = (found.address, Some(https));
        Ok(())
    })
}

/// Close only what leads here. Everything else Tailscale serves stays.
fn close_tailscale() -> Res<()> {
    let state = store::read()?;
    let Some(https) = state.tailscale else {
        return Ok(());
    };
    let (name, serve) = tailnet()?;
    if leads(&serve, &name, https, state.port) == Leads::Here {
        tailscale(&["serve", &format!("--https={https}"), "off"])?;
    }
    store::change(|s| {
        (s.address, s.tailscale) = (String::new(), None);
        Ok(())
    })
}

// ---- Requests.

/// An origin: a scheme, a host and perhaps a port, in small letters.
fn origin(text: &str) -> Res<String> {
    let wrong = "Give the address as https://NAME or https://NAME:PORT. A phone keeps its sign-in only over HTTPS.";
    let address = text.trim().trim_end_matches('/').to_ascii_lowercase();
    let place = address.strip_prefix("https://").ok_or(wrong)?;
    let (host, port) = match place.rsplit_once(':') {
        Some((h, p)) => (h, p.parse::<u16>().map_err(|_| wrong)?),
        None => (place, 443),
    };
    let fits = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-');
    if host.is_empty() || host.len() > 253 || !host.bytes().all(fits) || port == 0 {
        return Err(wrong.into());
    }
    Ok(if port == 443 {
        format!("https://{host}")
    } else {
        address
    })
}

fn free(port: u16) -> bool {
    TcpListener::bind((Ipv4Addr::LOCALHOST, port)).is_ok()
}

fn running(port: u16) -> bool {
    let at = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    TcpStream::connect_timeout(&at, Duration::from_millis(300)).is_ok()
}

fn on(port: Option<u16>) -> Res<()> {
    installed(&folder()?.join(SERVICE))?;
    let was = store::read()?;
    let mine = was.port;
    let port = match port {
        Some(0..1024) => return Err("Choose a port from 1024 to 65535.".into()),
        Some(p) => p,
        None if running(mine) || free(mine) => mine,
        None => (mine.saturating_add(1)..=u16::MAX)
            .take(50)
            .find(|p| free(*p))
            .ok_or("No port is free for the page.")?,
    };
    if port != mine {
        if was.tailscale.is_some() {
            return Err("Tailscale leads to the port in use now. Turn the page off first.".into());
        }
        if !free(port) {
            return Err("Another program uses that port.".into());
        }
        store::change(|s| {
            s.port = port;
            Ok(())
        })?;
    }
    install()?;
    if env::var_os(SYNTHETIC).is_none() {
        let since = Instant::now();
        while !running(port) {
            if since.elapsed() > Duration::from_secs(10) {
                return Err(
                    "The page did not start. 'journalctl --user -u formation-phone' says why."
                        .into(),
                );
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    Ok(())
}

fn pair(read_only: bool) -> Res<Pair> {
    let (code, state) = store::change(|s| Ok((s.open(read_only)?, s.clone())))?;
    let base = if state.address.is_empty() {
        format!("http://localhost:{}", state.port)
    } else {
        state.address
    };
    let link = format!("{base}/#pair={code}");
    let qr = qr::code(&link).map(|c| qr::text(&c)).unwrap_or_default();
    Ok(Pair {
        code,
        minutes: store::CODE_MINUTES,
        link,
        qr,
    })
}

fn status(state: State) -> Answer {
    let (on, note) = match folder().and_then(|f| installed(&f.join(SERVICE))) {
        Ok(None) => (false, String::new()),
        Ok(Some(text)) => {
            let there = text
                .lines()
                .find_map(|l| l.strip_prefix("ExecStart=\"")?.split('"').next())
                .is_some_and(|p| Path::new(&p.replace("%%", "%")).exists());
            let gone = "The program it starts is gone, perhaps after an upgrade. Run 'formation phone on' again.";
            (true, if there { String::new() } else { gone.into() })
        }
        Err(why) => (false, why),
    };
    Answer {
        on,
        running: running(state.port),
        note,
        port: state.port,
        address: state.address,
        tailscale: state.tailscale.is_some(),
        devices: state
            .devices
            .into_iter()
            .filter(|d| d.seen + store::IDLE > store::now())
            .map(|d| Paired {
                id: d.id,
                name: d.name,
                read_only: d.read_only,
                seen: d.seen,
                alerts: d.push.is_some(),
            })
            .collect(),
        pair: None,
        offer: None,
    }
}

pub fn ask(ask: Ask) -> Res<Answer> {
    let (mut code, mut found) = (None, None);
    match ask {
        Ask::Status => {}
        Ask::On { port } => on(port)?,
        Ask::Off => {
            // The door first, so a fault here leaves nothing open behind it.
            store::change(|s| {
                s.forget_all();
                Ok(())
            })?;
            uninstall()?;
            close_tailscale()?;
            store::change(|s| {
                s.address.clear();
                Ok(())
            })?;
        }
        Ask::Pair { read_only } => code = Some(pair(read_only)?),
        Ask::Forget { device } => store::change(|s| {
            let before = s.devices.len();
            s.devices.retain(|d| d.id != device);
            if s.devices.len() == before {
                return Err(
                    "No paired device has that number. 'formation phone' lists them.".into(),
                );
            }
            Ok(())
        })?,
        Ask::Address { address } => {
            let address = if address.is_empty() {
                address
            } else {
                origin(&address)?
            };
            close_tailscale()?;
            store::change(|s| {
                s.address = address;
                Ok(())
            })?;
        }
        Ask::Tailscale => found = Some(offer(store::read()?.port)?.0),
        Ask::OpenTailscale => open_tailscale()?,
        Ask::CloseTailscale => close_tailscale()?,
    }
    let mut answer = status(store::read()?);
    (answer.pair, answer.offer) = (code, found);
    Ok(answer)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_a_port_that_leads_here_is_formations_own() {
        let name = "nova.tail1.ts.net";
        let at = |v: &Value, p| leads(v, name, p, 4717);
        let serve = json!({
            "TCP": {"443": {"HTTPS": true}, "4717": {"HTTPS": true}, "4718": {"TCPForward": "localhost:22"}, "4719": {"HTTPS": true}},
            "Web": {
                "nova.tail1.ts.net:443": {"Handlers": {"/": {"Proxy": "http://127.0.0.1:4717"}}},
                "nova.tail1.ts.net:4717": {"Handlers": {"/": {"Proxy": "http://127.0.0.1:4717"}}},
                "nova.tail1.ts.net:4719": {"Handlers": {"/": {"Proxy": "http://127.0.0.1:4717"}, "/x": {"Path": "/srv"}}},
            },
            "AllowFunnel": {"nova.tail1.ts.net:443": true},
            "Foreground": {"a": {"TCP": {"4720": {"HTTPS": true}}}},
        });
        // Open to the whole internet is never used, even if it leads here.
        assert_eq!(at(&serve, 443), Leads::Elsewhere);
        assert_eq!(at(&serve, 4717), Leads::Here);
        for taken in [4718, 4719, 4720] {
            assert_eq!(at(&serve, taken), Leads::Elsewhere);
        }
        assert_eq!(at(&serve, 4721), Leads::Nowhere);
        assert_eq!(at(&Value::Null, 4717), Leads::Nowhere);
    }

    #[test]
    fn an_address_is_an_https_origin() {
        assert_eq!(
            origin(" https://Me.Example:443/ ").unwrap(),
            "https://me.example"
        );
        assert_eq!(
            origin("https://me.example:8443").unwrap(),
            "https://me.example:8443"
        );
        for bad in [
            "http://me.example",
            "me.example",
            "https://",
            "https://a b",
            "https://a/b",
            "https://u@a",
            "https://a:x",
            "https://a:0",
        ] {
            assert!(origin(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_service_ends_only_the_page_and_names_its_program_exactly() {
        let text = unit(Path::new("/opt/a b/formation-phone")).unwrap();
        assert!(text.starts_with(MARK) && text.contains("KillMode=process\n"));
        assert!(text.contains("ExecStart=\"/opt/a b/formation-phone\" --serve\n"));
        assert!(unit(Path::new("/opt/$X/p")).is_err() && word("a\nb").is_err());
    }
}
