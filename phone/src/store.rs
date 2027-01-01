//! What the phone host keeps: its settings, the devices its owner paired and
//! the codes that are open now. One private file, replaced as a whole.
//! Tokens and codes are kept only as digests.
use crate::Res;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use ring::{
    digest,
    rand::{SecureRandom, SystemRandom},
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    fs::{self, File},
    io::{Read, Write},
    os::{
        fd::AsRawFd,
        unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    },
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

const UNREADABLE: &str =
    "The phone settings cannot be read. Formation left them alone: phone/state.json in its library.";
const DAY: i64 = 86_400;
/// A device that has not been here for this long has to pair again.
pub const IDLE: i64 = 30 * DAY;
pub const CODE_MINUTES: i64 = 10;
/// Wrong codes after which every open code is closed.
const WRONG: u32 = 5;
pub const MAX_DEVICES: usize = 20;
/// Nothing here is read aloud as something else, and nothing looks alike.
const LETTERS: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";
pub const DEFAULT_PORT: u16 = 4717;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub v: u32,
    pub port: u16,
    /// Where devices reach this computer, such as `https://name.example:8443`.
    #[serde(default)]
    pub address: String,
    /// The HTTPS port this program opened in Tailscale, which it may close.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tailscale: Option<u16>,
    /// The key that signs alerts, in PKCS #8. Made when first needed.
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub devices: Vec<Device>,
    #[serde(default)]
    codes: Vec<Code>,
    #[serde(default)]
    wrong: u32,
}

impl Default for State {
    fn default() -> Self {
        Self {
            v: 1,
            port: DEFAULT_PORT,
            address: String::new(),
            tailscale: None,
            key: String::new(),
            devices: vec![],
            codes: vec![],
            wrong: 0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Device {
    pub id: String,
    pub name: String,
    digest: String,
    /// It sees everything and changes nothing.
    #[serde(default)]
    pub read_only: bool,
    pub created: i64,
    pub seen: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub push: Option<Push>,
}

/// Where a browser takes its alerts, and the keys only that browser can open.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Push {
    pub endpoint: String,
    pub p256dh: String,
    pub auth: String,
    /// Name the goal and project on the lock screen. Off unless asked for.
    #[serde(default)]
    pub names: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Code {
    digest: String,
    until: i64,
    read_only: bool,
}

pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

pub fn random<const N: usize>() -> Res<[u8; N]> {
    let mut bytes = [0; N];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| "This computer gave no random numbers.")?;
    Ok(bytes)
}

pub fn digest(text: &[u8]) -> String {
    digest::digest(&digest::SHA256, text)
        .as_ref()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Compare two digests without saying where they first differ.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |n, (x, y)| n | (x ^ y)) == 0
}

/// A name somebody gave a device, short and with nothing hidden in it.
fn plain(name: &str) -> String {
    let text: String = name.chars().filter(|c| !crate::wb::hidden(*c)).collect();
    let text: String = text.trim().chars().take(40).collect();
    if text.is_empty() {
        "Browser".into()
    } else {
        text
    }
}

impl State {
    /// A code to type on another device once, as `ABCD-EFGH`.
    pub fn open(&mut self, read_only: bool) -> Res<String> {
        self.tidy();
        if self.devices.len() >= MAX_DEVICES {
            return Err(format!(
                "{MAX_DEVICES} devices are paired. Forget one first."
            ));
        }
        let mut code = String::new();
        while code.len() < 8 {
            let [byte] = random::<1>()?;
            // Leave out the values that would favour the first letters.
            let most = u8::MAX - u8::MAX % LETTERS.len() as u8;
            if byte < most {
                code.push(LETTERS[usize::from(byte) % LETTERS.len()] as char);
            }
        }
        self.wrong = 0;
        self.codes.truncate(4);
        self.codes.push(Code {
            digest: digest(code.as_bytes()),
            until: now() + CODE_MINUTES * 60,
            read_only,
        });
        Ok(format!("{}-{}", &code[..4], &code[4..]))
    }

    /// Take a code and pair the device that brought it. Returns its id and
    /// the secret it keeps. `None` when the code is wrong, used or too old.
    pub fn pair(&mut self, code: &str, name: &str) -> Res<Option<(String, String)>> {
        self.tidy();
        let typed: String = code
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .collect::<String>()
            .to_ascii_uppercase();
        let typed = digest(typed.as_bytes());
        let Some(at) = self.codes.iter().position(|c| same(&c.digest, &typed)) else {
            if !self.codes.is_empty() {
                self.wrong += 1;
            }
            if self.wrong >= WRONG {
                self.codes.clear();
            }
            return Ok(None);
        };
        let code = self.codes.remove(at);
        let secret = B64.encode(random::<32>()?);
        let id: String = random::<4>()?.iter().map(|b| format!("{b:02x}")).collect();
        self.devices.push(Device {
            id: id.clone(),
            name: plain(name),
            digest: digest(secret.as_bytes()),
            read_only: code.read_only,
            created: now(),
            seen: now(),
            push: None,
        });
        Ok(Some((id, secret)))
    }

    pub fn device(&self, id: &str, secret: &str) -> Option<&Device> {
        let given = digest(secret.as_bytes());
        self.devices
            .iter()
            .find(|d| d.id == id && same(&d.digest, &given) && d.seen + IDLE > now())
    }

    /// Codes still open, to say so.
    pub fn open_codes(&self) -> usize {
        self.codes.iter().filter(|c| c.until > now()).count()
    }

    pub fn forget_all(&mut self) {
        self.devices.clear();
        self.codes.clear();
    }

    fn tidy(&mut self) {
        let now = now();
        // A clock that was set back must not keep a code open for long.
        self.codes
            .retain(|c| c.until > now && c.until <= now + CODE_MINUTES * 60);
        self.devices.retain(|d| d.seen + IDLE > now);
    }
}

/// Formation's library, which has to be private.
pub fn library() -> Res<PathBuf> {
    let absolute = |k: &str| {
        std::env::var_os(k)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    };
    Ok(absolute("XDG_DATA_HOME")
        .or_else(|| absolute("HOME").map(|h| h.join(".local/share")))
        .ok_or("This computer names no home folder for you.")?
        .join("formation"))
}

pub fn folder() -> Res<PathBuf> {
    let folder = library()?.join("phone");
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&folder)
        .map_err(|_| "Formation's folder for phones could not be made.")?;
    let private = |p: &Path| {
        fs::symlink_metadata(p).is_ok_and(|m| {
            // SAFETY: a plain system call that cannot fail.
            m.is_dir() && m.mode() & 0o077 == 0 && m.uid() == unsafe { libc::getuid() }
        })
    };
    if !private(&folder) || folder.parent().is_none_or(|p| !private(p)) {
        return Err("Formation's library must be a private folder (0700).".into());
    }
    Ok(folder)
}

/// One document from that folder. A missing one is its default.
pub fn load<T: DeserializeOwned + Default>(name: &str) -> Res<T> {
    let path = folder()?.join(name);
    let file = File::options()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path);
    let file = match file {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(T::default()),
        other => other.map_err(|_| UNREADABLE)?,
    };
    let mut text = vec![];
    file.take(4 * 1024 * 1024)
        .read_to_end(&mut text)
        .map_err(|_| UNREADABLE)?;
    serde_json::from_slice(&text).map_err(|_| UNREADABLE.into())
}

pub fn save(name: &str, value: &impl Serialize) -> Res<()> {
    let folder = folder()?;
    let new = folder.join(format!(".{name}.new"));
    let write = || -> std::io::Result<()> {
        let _ = fs::remove_file(&new);
        let mut file = File::options()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&new)?;
        file.write_all(&serde_json::to_vec(value)?)?;
        file.sync_all()?;
        fs::rename(&new, folder.join(name))?;
        File::open(&folder)?.sync_all()
    };
    write().map_err(|_| "The phone settings could not be saved.".into())
}

pub fn read() -> Res<State> {
    let state: State = load("state.json")?;
    if state.v != 1 {
        return Err("A newer Formation keeps the phone settings. Use that version.".into());
    }
    Ok(state)
}

/// Read, change and save in one step. Two programs take turns.
pub fn change<T>(how: impl FnOnce(&mut State) -> Res<T>) -> Res<T> {
    let lock = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(folder()?.join("state.lock"))
        .map_err(|_| "The phone settings could not be locked.")?;
    // SAFETY: the descriptor is open for as long as `lock` lives.
    if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX) } != 0 {
        return Err("The phone settings could not be locked.".into());
    }
    let mut state = read()?;
    let answer = how(&mut state)?;
    save("state.json", &state)?;
    Ok(answer)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_pairs_one_device_once() {
        let mut s = State::default();
        let code = s.open(true).unwrap();
        assert_eq!(code.len(), 9);
        // Typed without its dash, in small letters.
        let typed = code.replace('-', " ").to_lowercase();
        let (id, secret) = s.pair(&typed, "  Phone\u{202e}\n ").unwrap().unwrap();
        assert!(s.pair(&code, "Again").unwrap().is_none());
        let d = s.device(&id, &secret).unwrap();
        assert!(d.read_only && d.name == "Phone");
        assert!(s.device(&id, "other").is_none() && s.device("ffffffff", &secret).is_none());
        assert!(!serde_json::to_string(&s).unwrap().contains(&secret));
    }

    #[test]
    fn a_few_wrong_codes_close_the_right_one() {
        let mut s = State::default();
        let code = s.open(false).unwrap();
        for _ in 0..WRONG - 1 {
            assert!(s.pair("AAAA-AAAA", "x").unwrap().is_none());
        }
        assert_eq!(s.open_codes(), 1);
        assert!(s.pair("", "x").unwrap().is_none());
        assert!(s.pair(&code, "x").unwrap().is_none() && s.devices.is_empty());
        // A new code starts again.
        let code = s.open(false).unwrap();
        assert!(s.pair(&code, "x").unwrap().is_some());
    }

    #[test]
    fn old_codes_and_idle_devices_end() {
        let mut s = State::default();
        let code = s.open(false).unwrap();
        let (id, secret) = s.pair(&code, "x").unwrap().unwrap();
        let code = s.open(false).unwrap();
        for until in [now() - 1, now() + DAY] {
            s.codes[0].until = until;
            assert!(s.clone().pair(&code, "x").unwrap().is_none());
        }
        s.devices[0].seen = now() - IDLE;
        assert!(s.device(&id, &secret).is_none());
        s.open(false).unwrap();
        assert!(s.devices.is_empty());
    }
}
