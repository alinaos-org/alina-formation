//! What two copies of Formation say to each other over one SSH connection.
//!
//! A frame is one plain line, then text of an announced length, then bytes of
//! an announced length and digest. A login shell may print before the first
//! frame, so lines that are not a frame are passed over. Neither side trusts
//! the other's lengths beyond the bounds here.
use super::super::runner::Finish;
use crate::{Result, bench::*, snapshot};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    io::{self, Read, Write},
};

pub(super) const PROTOCOL: u32 = 1;
const MARK: &str = "formation-remote";
const MAX_TEXT: u64 = 64 << 20;
pub(super) const MAX_BLOB: u64 = 512 << 20;
/// What a login shell may print before the first frame.
const MAX_NOISE: usize = 1 << 20;
pub(super) const OTHER_VERSION: &str = "speaks another version of this protocol";

/// One check, whole. The computer that runs it needs nothing else but the
/// files of `head`.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in super::super) struct Job {
    /// Chosen and written down before anything is sent, so sending it again
    /// can only find the same job.
    pub id: String,
    pub space: String,
    pub head: String,
    /// The grant's settings with this one command.
    pub runner: Runner,
    /// Start with an empty kept cache.
    #[serde(default)]
    pub fresh: bool,
}

/// One row, by column.
pub(super) type Row = BTreeMap<String, Value>;

/// A run and its parts while they move between two ledgers.
#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Parcel {
    pub schema: i64,
    pub run: String,
    pub trip: String,
    pub identity: String,
    /// The grant, on the way out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grant: Option<Runner>,
    pub spaces: Vec<Row>,
    pub marks: Vec<Row>,
    pub checks: Vec<Row>,
    pub runs: Vec<Row>,
    pub steps: Vec<Row>,
    /// How many of the bytes that follow belong to each copy, in order.
    pub packs: Vec<(String, usize)>,
    /// What its owner attached to the goal, on the way out, in base64.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attached: Vec<(Attached, String)>,
    /// The pictures of pages, whose bytes follow those of the copies: the copy, the digest and how many bytes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pictures: Vec<(String, String, usize)>,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "ask", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Ask {
    /// Who is there, and which of these store paths are not.
    Hello {
        roots: Vec<String>,
    },
    /// Start a check, or follow it if it has started.
    Check {
        job: Box<Job>,
        known: Vec<String>,
    },
    Follow {
        space: String,
        job: String,
    },
    Stop {
        space: String,
        job: String,
    },
    /// Remove copies and runs nothing needs any more.
    Forget {
        spaces: Vec<String>,
        runs: Vec<String>,
        /// This computer is forgotten, so its Nix may clean up the tools too.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        tools: bool,
    },
    /// Fetch store paths from the caches that computer already uses.
    Fetch {
        roots: Vec<String>,
    },
    /// The rest of the connection is an export stream for the Nix store.
    Import,
    /// Take over a run and go on with it.
    RunPut {
        parcel: Box<Parcel>,
        advisor: Option<Advisor>,
        reviewer: Option<Advisor>,
    },
    RunFollow {
        run: String,
        trip: String,
    },
    RunStop {
        run: String,
        trip: String,
    },
    /// Give the run back. It stays there until it is forgotten.
    RunTake {
        run: String,
        trip: String,
        known: BTreeMap<String, Vec<String>>,
    },
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "answer", rename_all = "snake_case")]
pub(super) enum Answer {
    /// Still there.
    Wait,
    Hello {
        facts: Facts,
        missing: Vec<String>,
        schema: i64,
    },
    /// The files of the checkpoint are not there. These commits are.
    Need {
        have: Vec<String>,
    },
    Progress {
        seconds: u64,
        output_bytes: u64,
    },
    Done {
        finish: Finish,
    },
    /// Nothing there has that name.
    Absent,
    Forgotten {
        spaces: Vec<String>,
        runs: Vec<String>,
    },
    Missing {
        roots: Vec<String>,
    },
    Imported,
    /// The run as that computer sees it now. `held` while a process there
    /// still works on it.
    Run {
        view: Box<RunView>,
        held: bool,
        /// Why work there ended early, when it did.
        #[serde(default)]
        note: String,
    },
    Parcel {
        parcel: Box<Parcel>,
    },
    /// A plain reason why nothing was done.
    Refused {
        reason: String,
    },
}

pub(super) fn write_frame(
    out: &mut impl Write,
    body: &impl Serialize,
    blob: &[u8],
) -> io::Result<()> {
    let text = serde_json::to_vec(body)?;
    let digest = if blob.is_empty() {
        "-".to_owned()
    } else {
        snapshot::hash(blob)
    };
    // The line break first ends whatever a shell left on the line.
    let head = format!(
        "\n{MARK} {PROTOCOL} {} {} {digest}\n",
        text.len(),
        blob.len()
    );
    out.write_all(head.as_bytes())?;
    out.write_all(&text)?;
    out.write_all(blob)?;
    out.flush()
}

fn line(input: &mut impl Read, noise: &mut usize) -> io::Result<Vec<u8>> {
    let mut found = vec![];
    let mut byte = [0u8];
    loop {
        input.read_exact(&mut byte)?;
        *noise += 1;
        if *noise > MAX_NOISE {
            return Err(io::ErrorKind::InvalidData.into());
        }
        if byte[0] == b'\n' {
            return Ok(found);
        }
        // Only a short line can be a frame.
        if found.len() < 256 {
            found.push(byte[0]);
        }
    }
}

fn exactly(input: &mut impl Read, len: u64) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::with_capacity(len.min(1 << 20) as usize);
    input.take(len).read_to_end(&mut bytes)?;
    if bytes.len() as u64 != len {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    Ok(bytes)
}

/// The next frame. Reads no byte beyond it.
pub(super) fn read_frame<T: DeserializeOwned>(input: &mut impl Read) -> Result<(T, Vec<u8>)> {
    let mut noise = 0;
    let (text, blob, digest) = loop {
        let line = line(input, &mut noise)?;
        let line = String::from_utf8_lossy(&line);
        let words: Vec<&str> = line.trim_end_matches('\r').split(' ').collect();
        let [MARK, protocol, text, blob, digest] = words[..] else {
            continue;
        };
        if protocol != PROTOCOL.to_string() {
            return Err(OTHER_VERSION.into());
        }
        let (Ok(text), Ok(blob)) = (text.parse::<u64>(), blob.parse::<u64>()) else {
            continue;
        };
        break (text, blob, digest.to_owned());
    };
    if text > MAX_TEXT || blob > MAX_BLOB {
        return Err("A message from the other computer is too large.".into());
    }
    let text = exactly(input, text)?;
    let blob = exactly(input, blob)?;
    if !blob.is_empty() && snapshot::hash(&blob) != digest {
        return Err("A message from the other computer arrived damaged.".into());
    }
    Ok((serde_json::from_slice(&text)?, blob))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sent(answer: &Answer, blob: &[u8]) -> Vec<u8> {
        let mut out = vec![];
        write_frame(&mut out, answer, blob).unwrap();
        out
    }

    #[test]
    fn a_frame_survives_what_a_login_shell_prints() {
        let mut stream = b"Welcome to tower\nformation-remote is a tool".to_vec();
        stream.extend(sent(&Answer::Imported, b"\0\n\xffpack"));
        stream.extend(sent(&Answer::Absent, b""));
        let mut input = &stream[..];
        let (first, blob) = read_frame::<Answer>(&mut input).unwrap();
        assert!(matches!(first, Answer::Imported));
        assert_eq!(blob, b"\0\n\xffpack");
        let (second, blob) = read_frame::<Answer>(&mut input).unwrap();
        assert!(matches!(second, Answer::Absent) && blob.is_empty());
        assert!(read_frame::<Answer>(&mut input).is_err());
    }

    #[test]
    fn damaged_oversized_and_foreign_frames_are_refused() {
        let mut damaged = sent(&Answer::Wait, b"pack");
        *damaged.last_mut().unwrap() ^= 1;
        assert!(read_frame::<Answer>(&mut &damaged[..]).is_err());
        let cut = sent(&Answer::Wait, b"pack");
        assert!(read_frame::<Answer>(&mut &cut[..cut.len() - 1]).is_err());
        let large = format!("{MARK} {PROTOCOL} {} 0 -\n", MAX_TEXT + 1);
        assert!(read_frame::<Answer>(&mut large.as_bytes()).is_err());
        let other = format!("{MARK} 2 2 0 -\n{{}}");
        let error = read_frame::<Answer>(&mut other.as_bytes()).err().unwrap();
        assert_eq!(error.to_string(), OTHER_VERSION);
        let noise = vec![b'x'; MAX_NOISE + 1];
        assert!(read_frame::<Answer>(&mut &noise[..]).is_err());
    }
}
