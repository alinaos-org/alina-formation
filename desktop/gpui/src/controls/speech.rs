//! Optional local voice that reads one text aloud. Nothing speaks at startup.
//! The text goes to a synthesizer with no network and no files of the owner,
//! and the sound to the output this computer uses when it starts.
use super::voice::{Task, needed, output_dir, sandbox};
use crate::control_socket::millis;
use std::{
    io::{self, ErrorKind, IsTerminal, Read, Seek, SeekFrom, Write},
    process::Command,
    time::Duration,
};

const SPEAKER: Option<&str> = option_env!("FORMATION_READER");
const PLAYER: Option<&str> = option_env!("FORMATION_READER_PLAYER");
const SANDBOX: Option<&str> = option_env!("FORMATION_SPEECH_BWRAP");
const ROOTS: Option<&str> = option_env!("FORMATION_READER_ROOTS");
/// Enough for the longest answer with its question.
pub const MAX_TEXT: usize = 12 * 1024;
/// About twenty minutes of sound.
const MAX_SOUND: u64 = 64 * 1024 * 1024;
const HEADER: u64 = 44;

pub fn supported() -> bool {
    [SPEAKER, PLAYER, SANDBOX, ROOTS]
        .iter()
        .all(Option::is_some)
}

/// What the synthesizer reads. Control characters end a phrase, and a mark
/// that could begin a command for the synthesizer is left out.
fn plain(text: &str) -> io::Result<String> {
    if text.len() > MAX_TEXT || text.trim().is_empty() {
        return Err(ErrorKind::InvalidInput.into());
    }
    Ok(text
        .chars()
        .map(|c| match c {
            '\n' => '\n',
            '<' | '>' | '[' | ']' => ' ',
            c if c.is_control() => ' ',
            c => c,
        })
        .collect())
}

/// The sample rate, when this is the sound that is expected: one channel of
/// 16 bits. Its length is not read, since a pipe has none.
fn rate(header: &[u8]) -> Option<u32> {
    let number = |at: usize| Some(u16::from_le_bytes([*header.get(at)?, *header.get(at + 1)?]));
    let fits = header.len() as u64 == HEADER
        && &header[..4] == b"RIFF"
        && &header[8..16] == b"WAVEfmt "
        && &header[36..40] == b"data"
        && (number(20)?, number(22)?, number(34)?) == (1, 1, 16);
    let rate = u32::from_le_bytes(header.get(24..28)?.try_into().ok()?);
    (fits && (8000..=48000).contains(&rate)).then_some(rate)
}

/// One text on its way to the ear. Dropping it stops the sound at once.
pub struct Job {
    task: Task,
    playing: bool,
}

impl Job {
    pub fn start(text: &str) -> io::Result<Self> {
        let text = plain(text)?;
        // Refuse before any work when there is no private way to the output.
        output_dir()?;
        let mut input = super::voice::memory()?;
        input.write_all(text.as_bytes())?;
        input.rewind()?;
        let mut cmd = sandbox(needed(SANDBOX)?, needed(ROOTS)?)?;
        cmd.stdin(input)
            .args(["--", needed(SPEAKER)?, "--stdin", "--stdout", "-b", "1"])
            .args(["-v", "en-us", "-s", "170"]);
        Ok(Self {
            task: Task::start(&mut cmd, MAX_SOUND, 20_000)?,
            playing: false,
        })
    }

    fn play(&mut self) -> io::Result<()> {
        let mut sound = self.task.output.try_clone()?;
        let long = sound.seek(SeekFrom::End(0))?;
        sound.rewind()?;
        let mut header = [0; HEADER as usize];
        sound.read_exact(&mut header)?;
        let rate = rate(&header).ok_or(ErrorKind::InvalidData)?;
        if long <= HEADER {
            return Err(ErrorKind::InvalidData.into());
        }
        let ms = (long - HEADER) * 1000 / (2 * u64::from(rate));
        let mut cmd = Command::new(needed(PLAYER)?);
        cmd.env_clear()
            .env("XDG_RUNTIME_DIR", output_dir()?)
            .env("LANG", "C.UTF-8")
            .stdin(sound)
            .args(["--remote", "pipewire-0", "--raw", "--format", "s16"])
            .args(["--rate", &rate.to_string(), "--channels", "1"])
            .args(["--media-role", "Accessibility"])
            // A private text must not move to a speaker when the headset or
            // glasses it began on are gone.
            .args([
                "--properties",
                "{ node.dont-reconnect=true node.dont-fallback=true node.dont-move=true node.follow-default-target=false }",
                "-",
            ]);
        self.task = Task::start(&mut cmd, 16 * 1024 * 1024, ms + 10_000)?;
        self.playing = true;
        Ok(())
    }

    /// True once everything was read.
    pub fn check(&mut self) -> io::Result<bool> {
        if let Some(status) = self.task.child.try_wait()? {
            if !status.success() {
                return Err(ErrorKind::BrokenPipe.into());
            }
            if self.playing {
                return Ok(true);
            }
            self.play()?;
        } else if millis()? >= self.task.deadline {
            return Err(ErrorKind::TimedOut.into());
        }
        Ok(false)
    }
}

/// Read piped text aloud and wait for the end, for a command.
pub fn speak() -> io::Result<()> {
    if io::stdin().is_terminal() {
        return Err(ErrorKind::InvalidInput.into());
    }
    let mut text = String::new();
    io::stdin()
        .take(MAX_TEXT as u64 + 1)
        .read_to_string(&mut text)?;
    let mut job = Job::start(&text)?;
    while !job.check()? {
        std::thread::sleep(Duration::from_millis(20));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_text_within_the_limit_is_read() {
        assert!(plain("").is_err() && plain(" \n").is_err());
        assert!(plain(&"a".repeat(MAX_TEXT + 1)).is_err());
        assert_eq!(
            plain("It\u{1} adds <b>\n[[x]] twice.").unwrap(),
            "It  adds  b \n  x   twice."
        );
    }

    #[test]
    fn only_the_expected_sound_is_played() {
        let mut header = Vec::new();
        header.extend(b"RIFF\x24\xf0\xff\x7fWAVEfmt ");
        header.extend([16, 0, 0, 0, 1, 0, 1, 0]);
        header.extend(22050u32.to_le_bytes());
        header.extend(44100u32.to_le_bytes());
        header.extend([2, 0, 16, 0]);
        header.extend(b"data\x00\xf0\xff\x7f");
        assert_eq!(rate(&header), Some(22050));
        assert_eq!(rate(&header[..43]), None);
        for (at, wrong) in [(0, 0), (20, 3), (22, 2), (34, 8), (24, 0)] {
            let mut other = header.clone();
            other[at] = wrong;
            if at == 24 {
                other[25] = 0;
            }
            assert_eq!(rate(&other), None, "{at}");
        }
    }
}
