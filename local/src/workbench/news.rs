//! Whether a newer Formation exists. The owner turns it on. Then GitHub is
//! asked once a day for the latest release of Formation's own repository, and
//! only the version number is read from the answer. The request says nothing
//! about the owner or this computer beyond what any connection shows.
//! Nothing is downloaded or installed.
use super::{background, notice, now};
use crate::Result;
use rusqlite::{Connection, params};
use std::{io::Read, time::Duration};

const LATEST: &str = "https://api.github.com/repos/alinaos-org/alina-formation/releases/latest";
const DAY: i64 = 86_400;
/// How soon it is asked again when there was no answer.
const AGAIN: i64 = 6 * 3600;
const MOST: u64 = 1024 * 1024;
const FAILED: &str = "GitHub did not name the newest version. Try again later.";

type Version = [u64; 3];

/// Exactly three numbers, with or without the letter a release tag has.
fn version(text: &str) -> Option<Version> {
    let mut parts = text.strip_prefix('v').unwrap_or(text).split('.');
    let mut next = || {
        let part = parts.next()?;
        (!part.is_empty() && part.len() <= 6 && part.bytes().all(|b| b.is_ascii_digit()))
            .then(|| part.parse().ok())
            .flatten()
    };
    let found = [next()?, next()?, next()?];
    parts.next().is_none().then_some(found)
}

fn own() -> Version {
    version(env!("CARGO_PKG_VERSION")).unwrap_or_default()
}

fn say([a, b, c]: Version) -> String {
    format!("{a}.{b}.{c}")
}

fn fetch(url: &str) -> Result<Vec<u8>> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .proxy(None)
        .https_only(url.starts_with("https://"))
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(15)))
        .user_agent("Formation")
        .build()
        .into();
    let response = agent
        .get(url)
        .header("accept", "application/vnd.github+json")
        .call()
        .map_err(|_| FAILED)?;
    if response.status().as_u16() != 200 {
        return Err(FAILED.into());
    }
    let mut body = vec![];
    response
        .into_body()
        .into_reader()
        .take(MOST)
        .read_to_end(&mut body)
        .map_err(|_| FAILED)?;
    Ok(body)
}

fn read(body: &[u8]) -> Result<Version> {
    let release: serde_json::Value = serde_json::from_slice(body).map_err(|_| FAILED)?;
    if release["draft"] == true || release["prerelease"] == true {
        return Err(FAILED.into());
    }
    let tag = release["tag_name"].as_str().unwrap_or_default();
    version(tag).ok_or_else(|| FAILED.into())
}

/// Ask now and remember the answer. A check answers from its own folder.
fn ask(db: &Connection) -> Result<()> {
    let found = match background::answer("release")? {
        Some(body) => read(&body),
        None => fetch(LATEST).and_then(|body| read(&body)),
    };
    let found = match found {
        Ok(found) => found,
        Err(e) => {
            db.execute("UPDATE queue_policy SET news_at=?", [now() - DAY + AGAIN])?;
            return Err(e);
        }
    };
    let newest = say(found);
    let (before, tell): (String, bool) =
        db.query_row("SELECT newest,tell FROM queue_policy", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })?;
    db.execute(
        "UPDATE queue_policy SET news_at=?1,newest=?2",
        params![now(), newest],
    )?;
    if tell && before != newest && found > own() {
        notice::newer(&newest);
    }
    Ok(())
}

pub(super) fn set(db: &Connection, on: bool) -> Result<()> {
    if on {
        ask(db)?;
    }
    db.execute(
        "UPDATE queue_policy SET revision=revision+1,news=?1,
            newest=CASE WHEN ?1 THEN newest ELSE '' END WHERE news<>?1",
        [on],
    )?;
    Ok(())
}

/// Ask once a day while its owner wants it. No answer is no fault.
pub(super) fn daily(db: &Connection) -> Result<()> {
    let (on, at): (bool, i64) = db.query_row("SELECT news,news_at FROM queue_policy", [], |r| {
        Ok((r.get(0)?, r.get(1)?))
    })?;
    if on && !(0..DAY - 3600).contains(&(now() - at)) {
        let _ = ask(db);
    }
    Ok(())
}

/// The newest version, while it is newer than this one and its owner wants to
/// know. An upgrade since the last answer ends it.
pub(super) fn newer(db: &Connection) -> Result<Option<String>> {
    let (on, newest): (bool, String) =
        db.query_row("SELECT news,newest FROM queue_policy", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })?;
    Ok((on && version(&newest).is_some_and(|v| v > own())).then_some(newest))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader, Write},
        net::TcpListener,
    };

    #[test]
    fn a_version_is_three_numbers_and_compared_as_numbers() {
        assert_eq!(version("v0.10.2"), Some([0, 10, 2]));
        assert!(version("0.10.0") > version("0.9.9"));
        for bad in [
            "",
            "v1",
            "1.2",
            "1.2.3.4",
            "1.2.3-rc1",
            "1.2.x",
            "1..3",
            "+1.2.3",
        ] {
            assert_eq!(version(bad), None, "{bad}");
        }
        assert!(read(br#"{"tag_name":"v9.0.0","prerelease":true}"#).is_err());
        assert!(read(br#"{"message":"Not Found"}"#).is_err() && read(b"<html>").is_err());
        assert_eq!(read(br#"{"tag_name":"v9.0.0"}"#).unwrap(), [9, 0, 0]);
    }

    #[test]
    fn the_request_names_formation_and_nobody_else() {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/latest", server.local_addr().unwrap());
        let asked = std::thread::spawn(move || {
            let mut all = vec![];
            for (status, body) in [("200 OK", r#"{"tag_name":"v9.1.0"}"#), ("404 No", "{}")] {
                let (mut stream, _) = server.accept().unwrap();
                let mut lines = vec![];
                for line in BufReader::new(stream.try_clone().unwrap()).lines() {
                    let line = line.unwrap();
                    if line.is_empty() {
                        break;
                    }
                    lines.push(line.to_lowercase());
                }
                all.push(lines);
                write!(
                    stream,
                    "HTTP/1.1 {status}\r\nconnection: close\r\ncontent-length: {}\r\n\r\n{body}",
                    body.len()
                )
                .unwrap();
            }
            all
        });
        assert_eq!(read(&fetch(&url).unwrap()).unwrap(), [9, 1, 0]);
        assert!(fetch(&url).is_err());
        let sent = asked.join().unwrap().remove(0);
        assert!(
            sent.contains(&"user-agent: formation".to_owned()),
            "{sent:?}"
        );
        let names: Vec<_> = sent[1..]
            .iter()
            .filter_map(|l| l.split(':').next())
            .collect();
        assert!(
            names
                .iter()
                .all(|n| ["host", "user-agent", "accept", "accept-encoding"].contains(n)),
            "{names:?}"
        );
    }
}
