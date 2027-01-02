//! A small HTTP/1.1 server for one owner's devices. One request for each
//! connection, with limits on time and size. It listens on this computer
//! only. Something that speaks HTTPS, such as Tailscale, stands in front.
use std::{
    io::{Read, Write},
    net::{Shutdown, TcpListener, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

const HEAD: usize = 16 * 1024;
const BODY: usize = 96 * 1024;
/// One attached picture or text, in base64. The page makes a picture smaller
/// first, so a usual one is far below this.
const FILE: usize = 6 * 1024 * 1024;
/// Only a device that says it is paired may send that much. Whether it is, is
/// looked at next.
const FILES: &str = "/api/attach";
const PATIENCE: Duration = Duration::from_secs(15);
const AT_ONCE: usize = 64;

pub struct Request {
    pub method: String,
    pub path: String,
    query: String,
    headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Request {
    /// A header that came once. Two of a kind count as none.
    pub fn header(&self, name: &str) -> Option<&str> {
        let mut all = self.headers.iter().filter(|(k, _)| k == name);
        let first = all.next()?;
        all.next().is_none().then_some(&first.1)
    }

    pub fn has(&self, name: &str) -> bool {
        self.headers.iter().any(|(k, _)| k == name)
    }

    /// A plain word from the query. Nothing here needs more than that.
    pub fn word(&self, name: &str) -> &str {
        self.query
            .split('&')
            .filter_map(|p| p.split_once('='))
            .find(|(k, _)| *k == name)
            .map_or("", |(_, v)| v)
    }
}

pub struct Answer {
    pub status: u16,
    pub kind: &'static str,
    pub body: Vec<u8>,
    pub headers: Vec<(&'static str, String)>,
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        409 => "Conflict",
        413 => "Content Too Large",
        _ => "Service Unavailable",
    }
}

/// Read one request, or say with which status to refuse it.
fn read(stream: &mut TcpStream) -> Result<Request, u16> {
    let until = Instant::now() + PATIENCE;
    let mut bytes = vec![];
    let mut more = |bytes: &mut Vec<u8>| -> Result<(), u16> {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(400);
        }
        stream.set_read_timeout(Some(left)).map_err(|_| 400_u16)?;
        let mut part = [0; 8192];
        match stream.read(&mut part) {
            Ok(n @ 1..) => {
                bytes.extend(&part[..n]);
                Ok(())
            }
            _ => Err(400),
        }
    };
    let (mut request, length, start) = loop {
        more(&mut bytes)?;
        let mut fields = [httparse::EMPTY_HEADER; 64];
        let mut head = httparse::Request::new(&mut fields);
        match head.parse(&bytes) {
            Ok(httparse::Status::Complete(start)) => {
                let text = |b: &[u8]| String::from_utf8(b.to_vec()).map_err(|_| 400_u16);
                let mut headers = vec![];
                for h in head.headers.iter() {
                    headers.push((h.name.to_ascii_lowercase(), text(h.value)?));
                }
                let target = head.path.ok_or(400_u16)?;
                let (path, query) = target.split_once('?').unwrap_or((target, ""));
                let request = Request {
                    method: head.method.ok_or(400_u16)?.into(),
                    path: path.into(),
                    query: query.into(),
                    headers,
                    body: vec![],
                };
                if request.has("transfer-encoding") {
                    return Err(400);
                }
                let length = match request.header("content-length") {
                    Some(n) => n.parse::<usize>().map_err(|_| 400_u16)?,
                    None if request.has("content-length") => return Err(400),
                    None => 0,
                };
                let large = request.path == FILES && request.has("cookie");
                if length > if large { FILE } else { BODY } {
                    return Err(413);
                }
                break (request, length, start);
            }
            Ok(httparse::Status::Partial) if bytes.len() < HEAD => {}
            _ => return Err(400),
        }
    };
    while bytes.len() < start + length {
        more(&mut bytes)?;
    }
    request.body = bytes[start..start + length].to_vec();
    Ok(request)
}

fn write(stream: &mut TcpStream, answer: &Answer, head: bool) {
    let mut text = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\
         X-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\n\
         Cross-Origin-Opener-Policy: same-origin\r\nCross-Origin-Resource-Policy: same-origin\r\n\
         X-Frame-Options: DENY\r\nX-Robots-Tag: noindex\r\n\
         Permissions-Policy: camera=(), microphone=(), geolocation=()\r\n\
         Content-Security-Policy: default-src 'none'; script-src 'self'; style-src 'self'; \
         img-src 'self'; connect-src 'self'; manifest-src 'self'; worker-src 'self'; \
         base-uri 'none'; form-action 'none'; frame-ancestors 'none'\r\n",
        answer.status,
        reason(answer.status),
        answer.kind,
        answer.body.len()
    );
    for (name, value) in &answer.headers {
        text += &format!("{name}: {value}\r\n");
    }
    text += "\r\n";
    let _ = stream.set_write_timeout(Some(PATIENCE));
    let _ = stream.write_all(text.as_bytes());
    if !head {
        let _ = stream.write_all(&answer.body);
    }
    let _ = stream.flush();
    let _ = stream.shutdown(Shutdown::Write);
}

pub fn refusal(status: u16, why: &str) -> Answer {
    Answer {
        status,
        kind: "application/json",
        body: serde_json::json!({"error": why}).to_string().into(),
        headers: vec![("Cache-Control", "no-store".into())],
    }
}

/// Answer until the program ends.
pub fn serve(listener: &TcpListener, answer: impl Fn(&Request) -> Answer + Send + Sync + 'static) {
    let answer = Arc::new(answer);
    let open = Arc::new(AtomicUsize::new(0));
    for stream in listener.incoming() {
        let Ok(mut stream) = stream else {
            // Out of descriptors, perhaps. Do not spin on it.
            thread::sleep(Duration::from_millis(100));
            continue;
        };
        if open.fetch_add(1, Ordering::SeqCst) >= AT_ONCE {
            open.fetch_sub(1, Ordering::SeqCst);
            write(&mut stream, &refusal(503, "Too many at once."), false);
            continue;
        }
        let (answer, count) = (answer.clone(), open.clone());
        let begun = thread::Builder::new().spawn(move || {
            // Counted down even if answering fails badly.
            struct Done(Arc<AtomicUsize>);
            impl Drop for Done {
                fn drop(&mut self) {
                    self.0.fetch_sub(1, Ordering::SeqCst);
                }
            }
            let _done = Done(count);
            match read(&mut stream) {
                Ok(request) => {
                    let head = request.method == "HEAD";
                    write(&mut stream, &answer(&request), head);
                }
                Err(status) => write(&mut stream, &refusal(status, "Not understood."), false),
            }
        });
        if begun.is_err() {
            open.fetch_sub(1, Ordering::SeqCst);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn talk(parts: &[&str]) -> Result<Request, u16> {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let mut server = listener.accept().unwrap().0;
        for part in parts {
            client.write_all(part.as_bytes()).unwrap();
        }
        client.shutdown(Shutdown::Write).unwrap();
        read(&mut server)
    }

    #[test]
    fn one_request_is_read_whole_and_odd_ones_are_refused() {
        let r = talk(&[
            "POST /api/act?x=1&run=ab HTTP/1.1\r\nHost: a\r\nContent-",
            "Length: 4\r\n\r\nbo",
            "dyGET / HTTP/1.1\r\n\r\n",
        ])
        .ok()
        .unwrap();
        assert_eq!((r.path.as_str(), &r.body[..]), ("/api/act", &b"body"[..]));
        assert_eq!((r.word("run"), r.word("none")), ("ab", ""));
        let twice = talk(&["GET / HTTP/1.1\r\nHost: a\r\nHost: b\r\n\r\n"])
            .ok()
            .unwrap();
        assert!(twice.header("host").is_none());
        for (bad, status) in [
            ("nonsense\r\n\r\n", 400),
            ("POST / HTTP/1.1\r\nContent-Length: 9999999\r\n\r\n", 413),
            ("POST / HTTP/1.1\r\nContent-Length: 5\r\n\r\nabc", 400),
            (
                "POST / HTTP/1.1\r\nContent-Length: 1\r\nContent-Length: 2\r\n\r\nab",
                400,
            ),
            (
                "POST / HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n0\r\n\r\n",
                400,
            ),
        ] {
            assert_eq!(talk(&[bad]).err(), Some(status), "{bad}");
        }
        let long = format!("GET / HTTP/1.1\r\nA: {}\r\n\r\n", "x".repeat(HEAD * 2));
        assert_eq!(talk(&[&long]).err(), Some(400));
    }
}
