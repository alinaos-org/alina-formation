//! Optional local, one-shot English dictation. No listening at startup.
//! The recorder and the network-isolated decoder never receive a project,
//! a command socket, an account, an output destination or an approval.
use crate::control_socket::millis;
use std::{
    fs::File,
    io::{self, ErrorKind, IsTerminal, Read, Seek, Write},
    os::{
        fd::FromRawFd,
        unix::{
            fs::{FileTypeExt, MetadataExt},
            process::CommandExt,
        },
    },
    path::PathBuf,
    process::{Child, Command, Stdio},
    time::Duration,
};

const RECORDER: Option<&str> = option_env!("FORMATION_SPEECH_RECORDER");
const MODEL: Option<&str> = option_env!("FORMATION_SPEECH_MODEL");
const DECODER: Option<&str> = option_env!("FORMATION_SPEECH_DECODER");
const SANDBOX: Option<&str> = option_env!("FORMATION_SPEECH_BWRAP");
const ROOTS: Option<&str> = option_env!("FORMATION_SPEECH_ROOTS");
const RATE: usize = 16000;
const SAMPLES: usize = 8 * RATE;
const MAX_PCM: usize = SAMPLES * 2;
const MAX_TEXT: u64 = 4096;
pub fn supported() -> bool {
    [RECORDER, MODEL, DECODER, SANDBOX, ROOTS]
        .iter()
        .all(Option::is_some)
}
pub(super) fn needed<T>(value: Option<T>) -> io::Result<T> {
    value.ok_or(ErrorKind::NotFound.into())
}

pub(super) fn memory() -> io::Result<File> {
    // SAFETY: a successful memfd_create returns a new owned descriptor.
    let fd = unsafe { libc::memfd_create(c"formation-dictation".as_ptr(), libc::MFD_CLOEXEC) };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(unsafe { File::from_raw_fd(fd) })
}

pub(super) struct Task {
    pub(super) child: Child,
    pub(super) output: File,
    pub(super) deadline: u64,
}
impl Drop for Task {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
impl Task {
    pub(super) fn start(cmd: &mut Command, limit: u64, ms: u64) -> io::Result<Self> {
        let output = memory()?;
        cmd.current_dir("/")
            .stdout(output.try_clone()?)
            .stderr(Stdio::null());
        let parent = std::process::id();
        // SAFETY: limit output and couple the child lifetime to the parent.
        // Only async-signal-safe Linux calls in the child between fork/exec.
        unsafe {
            cmd.pre_exec(move || {
                let max = libc::rlimit {
                    rlim_cur: limit,
                    rlim_max: limit,
                };
                if libc::setrlimit(libc::RLIMIT_FSIZE, &max) != 0
                    || libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL) != 0
                    || libc::getppid() as u32 != parent
                {
                    return Err(ErrorKind::PermissionDenied.into());
                }
                Ok(())
            });
        }
        let deadline = millis()? + ms;
        let child = cmd.spawn()?;
        Ok(Self {
            child,
            output,
            deadline,
        })
    }
    fn bytes(&mut self, limit: u64) -> io::Result<Vec<u8>> {
        self.output.rewind()?;
        let mut bytes = Vec::new();
        Read::by_ref(&mut self.output)
            .take(limit + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() as u64 > limit {
            return Err(ErrorKind::InvalidData.into());
        }
        Ok(bytes)
    }
    fn text(&mut self) -> io::Result<String> {
        let bytes = self.bytes(MAX_TEXT)?;
        let text = std::str::from_utf8(&bytes)
            .map_err(|_| ErrorKind::InvalidData)?
            .trim();
        if text.is_empty() || text.chars().count() > 935 || text.chars().any(char::is_control) {
            return Err(ErrorKind::InvalidData.into());
        }
        Ok(text.into())
    }
}

// Encapsulate existing 16 kHz mono, signed little-endian PCM for the decoder.
// Accept at most eight seconds and reject silence before recognition.
fn audio_input(pcm: &[u8]) -> io::Result<File> {
    if pcm.len() < RATE / 2
        || pcm.len() > MAX_PCM
        || !pcm.len().is_multiple_of(2)
        || pcm
            .as_chunks::<2>()
            .0
            .iter()
            .filter(|p| i16::from_le_bytes([p[0], p[1]]).unsigned_abs() > 200)
            .take(161)
            .count()
            < 160
    {
        return Err(ErrorKind::InvalidInput.into());
    }
    let mut f = memory()?;
    let size = pcm.len() as u32;
    f.write_all(b"RIFF")?;
    f.write_all(&(size + 36).to_le_bytes())?;
    f.write_all(b"WAVEfmt ")?;
    f.write_all(&16u32.to_le_bytes())?;
    f.write_all(&[1, 0, 1, 0])?;
    f.write_all(&(RATE as u32).to_le_bytes())?;
    f.write_all(&(2 * RATE as u32).to_le_bytes())?;
    f.write_all(&[2, 0, 16, 0])?;
    f.write_all(b"data")?;
    f.write_all(&size.to_le_bytes())?;
    f.write_all(pcm)?;
    f.rewind()?;
    Ok(f)
}
/// A program that sees no network, no home folder and only the listed store
/// paths it needs.
pub(super) fn sandbox(bwrap: &str, roots: &str) -> io::Result<Command> {
    let mut cmd = Command::new(bwrap);
    cmd.env_clear().env("LANG", "C.UTF-8").args([
        "--unshare-all",
        "--die-with-parent",
        "--new-session",
        "--cap-drop",
        "ALL",
        "--dev",
        "/dev",
        "--proc",
        "/proc",
        "--tmpfs",
        "/tmp",
        "--chdir",
        "/tmp",
    ]);
    for path in std::fs::read_to_string(roots)?.lines() {
        if !path.starts_with("/nix/store/") || path[11..].contains('/') {
            return Err(ErrorKind::InvalidInput.into());
        }
        cmd.args(["--ro-bind", path, path]);
    }
    Ok(cmd)
}
fn decode(pcm: &[u8]) -> io::Result<Task> {
    let audio = audio_input(pcm)?;
    let mut cmd = sandbox(needed(SANDBOX)?, needed(ROOTS)?)?;
    cmd.stdin(audio).args([
        "--",
        needed(DECODER)?,
        "--model",
        needed(MODEL)?,
        "-t",
        "3",
        "-l",
        "en",
        "--no-timestamps",
        "--no-prints",
        "--no-gpu",
        "-otxt",
        "-of",
        "-",
        "-f",
        "-",
    ]);
    Task::start(&mut cmd, MAX_TEXT + 1, 15000)
}

/// Piped PCM only. An external host gets text, never an action or approval.
pub fn transcribe() -> io::Result<()> {
    if io::stdin().is_terminal() || io::stdout().is_terminal() || !supported() {
        return Err(ErrorKind::InvalidInput.into());
    }
    let mut pcm = Vec::new();
    io::stdin().take(MAX_PCM as u64 + 1).read_to_end(&mut pcm)?;
    let mut task = decode(&pcm)?;
    drop(pcm);
    while millis()? < task.deadline {
        if let Some(status) = task.child.try_wait()? {
            if !status.success() {
                return Err(ErrorKind::InvalidData.into());
            }
            let text = task.text()?;
            serde_json::to_writer(io::stdout(), &serde_json::json!({"v":1,"text":text}))?;
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    Err(ErrorKind::TimedOut.into())
}

/// The owner's own PipeWire socket, which nobody else can reach.
pub(super) fn output_dir() -> io::Result<PathBuf> {
    let dir = PathBuf::from(needed(std::env::var_os("XDG_RUNTIME_DIR"))?);
    let meta = dir.symlink_metadata()?;
    let sock = dir.join("pipewire-0").symlink_metadata()?;
    // SAFETY: geteuid has no inputs.
    let owner = unsafe { libc::geteuid() };
    if !dir.is_absolute()
        || !meta.is_dir()
        || meta.uid() != owner
        || meta.mode() & 0o077 != 0
        || sock.uid() != owner
        || !sock.file_type().is_socket()
    {
        return Err(ErrorKind::PermissionDenied.into());
    }
    Ok(dir)
}

pub struct Job {
    task: Task,
    pub listening: bool,
}
impl Job {
    pub fn start() -> io::Result<Self> {
        let dir = output_dir()?;
        let mut record = Command::new(needed(RECORDER)?);
        record
            .env_clear()
            .env("XDG_RUNTIME_DIR", dir)
            .env("LANG", "C.UTF-8")
            .stdin(Stdio::null())
            .args([
                "--remote",
                "pipewire-0",
                "--raw",
                "--format",
                "s16",
                "--rate",
                "16000",
                "--channels",
                "1",
                "--media-role",
                "Communication",
                // One deliberate capture must not follow a replacement
                // microphone if the first source disappears or defaults change.
                "--properties",
                "{ node.dont-reconnect=true node.dont-fallback=true node.dont-move=true node.follow-default-target=false }",
                "--sample-count",
                &SAMPLES.to_string(),
                "-",
            ]);
        Ok(Self {
            task: Task::start(&mut record, MAX_PCM as u64 + 1, 8000)?,
            listening: true,
        })
    }
    pub fn finish(&mut self) -> io::Result<()> {
        if !self.listening {
            return Ok(());
        }
        self.task.child.kill()?;
        self.task.child.wait()?;
        let data = self.task.bytes(MAX_PCM as u64)?;
        self.task = decode(&data)?;
        self.listening = false;
        Ok(())
    }
    pub fn check(&mut self) -> io::Result<Option<String>> {
        if let Some(status) = self.task.child.try_wait()? {
            if !status.success() {
                return Err(ErrorKind::InvalidData.into());
            }
            if !self.listening {
                return self.task.text().map(Some);
            }
            let data = self.task.bytes(MAX_PCM as u64)?;
            self.task = decode(&data)?;
            self.listening = false;
        } else if millis()? >= self.task.deadline {
            if !self.listening {
                return Err(ErrorKind::TimedOut.into());
            }
            self.finish()?;
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_empty_truncated_and_overlong_input() {
        for n in [0, 1000, 32001, MAX_PCM + 2] {
            assert!(audio_input(&vec![0u8; n]).is_err());
        }
        assert!(audio_input(&vec![0u8; MAX_PCM]).is_err());
    }
}
