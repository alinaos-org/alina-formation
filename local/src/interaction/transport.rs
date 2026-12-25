//! Host owns fd 0 (bidirectional). An input adapter can write fd 1 only.
//! Validate both inherited channels before opening storage or sending hello.
use super::*;
use serde::{Serialize, de::DeserializeOwned};
use std::{
    io::{self, ErrorKind},
    os::fd::{AsRawFd, RawFd},
};

fn check_socket(fd: RawFd) -> io::Result<u64> {
    // SAFETY: all calls use initialized variables of the kernel's documented
    // type and pass the length of that same variable. No pointer is retained.
    unsafe {
        for (option, expected) in [
            (libc::SO_TYPE, libc::SOCK_SEQPACKET),
            (libc::SO_DOMAIN, libc::AF_UNIX),
        ] {
            let mut value = 0i32;
            let mut length = size_of::<i32>() as libc::socklen_t;
            if libc::getsockopt(
                fd,
                libc::SOL_SOCKET,
                option,
                (&raw mut value).cast(),
                &mut length,
            ) != 0
                || length as usize != size_of::<i32>()
                || value != expected
            {
                return Err(ErrorKind::PermissionDenied.into());
            }
        }
        let mut peer = libc::ucred {
            pid: 0,
            uid: 0,
            gid: 0,
        };
        let mut len = size_of::<libc::ucred>() as libc::socklen_t;
        if libc::getsockopt(
            fd,
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            (&raw mut peer).cast(),
            &mut len,
        ) != 0
            || len as usize != size_of::<libc::ucred>()
            || peer.uid != libc::geteuid()
            || peer.pid != libc::getppid()
            || peer.pid <= 0
        {
            return Err(ErrorKind::PermissionDenied.into());
        }
        for address in [libc::getsockname, libc::getpeername] {
            let mut socket: libc::sockaddr_un = std::mem::zeroed();
            let mut length = size_of::<libc::sockaddr_un>() as libc::socklen_t;
            if address(fd, (&raw mut socket).cast(), &mut length) != 0
                || length as usize != size_of::<libc::sa_family_t>()
            {
                return Err(ErrorKind::PermissionDenied.into());
            }
        }
        let mut stat: libc::stat = std::mem::zeroed();
        if libc::fstat(fd, &mut stat) != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(stat.st_ino)
    }
}

fn peers(ms: i32) -> io::Result<[libc::pollfd; 2]> {
    let mut list = [wire::poll(0), wire::poll(1)];
    wire::wait(&mut list, ms)?;
    Ok(list)
}

fn still_private(priority_stop: bool) -> Answer<()> {
    // Never present a pending result or commit an edit across a queued change
    // of route, input, cancellation or host disconnect.
    if peers(0)
        .map_err(|_| Reason::OutputLost)?
        .iter()
        .enumerate()
        .any(|(lane, e)| e.revents != 0 && !(priority_stop && lane == 1))
    {
        return Err(Reason::OutputLost);
    }
    Ok(())
}

fn parse<T: Serialize + DeserializeOwned>(bytes: &[u8], session: &str) -> Answer<Frame<T>> {
    let f: Frame<T> = serde_json::from_slice(bytes).map_err(|_| Reason::Invalid)?;
    // Serde can accept extra properties on internally tagged unit variants.
    // Require a lossless, closed shape even for no-argument actions.
    if f.v != VERSION
        || f.seq == 0
        || f.session != session
        || serde_json::to_value(&f).available()?
            != serde_json::from_slice::<serde_json::Value>(bytes).map_err(|_| Reason::Invalid)?
    {
        return Err(Reason::Invalid);
    }
    Ok(f)
}

#[derive(Default)]
struct Lane {
    seq: u64,
    hash: String,
    saved: Option<Reply>,
}
impl Lane {
    fn accept<T: Serialize>(&mut self, frame: &Frame<T>) -> Answer<Option<Reply>> {
        let digest = crate::snapshot::hash(&serde_json::to_vec(&frame.op).available()?);
        if self.seq == frame.seq {
            if self.hash != digest {
                return Err(Reason::Invalid);
            }
            return Ok(Some(self.saved.clone().unwrap_or(Reply::Rejected {
                reason: Reason::Duplicate,
            })));
        }
        if frame.seq != self.seq.checked_add(1).ok_or(Reason::Invalid)? {
            return Err(Reason::Invalid);
        }
        self.seq = frame.seq;
        self.hash = digest;
        self.saved = None;
        Ok(None)
    }
}

struct Broker {
    session: String,
    host: Lane,
    input: Lane,
    open: Option<Session>,
    start_by: u64,
}
impl Broker {
    fn next(&mut self, from: Channel, bytes: &[u8]) -> Answer<Reply> {
        if let Some(state) = self.open.as_ref() {
            remaining(state.deadline())?;
        } else {
            remaining(self.start_by)?;
        }
        match from {
            Channel::Host => {
                let frame = parse::<Host>(bytes, &self.session)?;
                if let Some(repeat) = self.host.accept(&frame)? {
                    return Ok(repeat);
                }
                let Some(state) = self.open.as_mut() else {
                    let open = Session::open(frame.op)?;
                    remaining(self.start_by)?;
                    still_private(false)?;
                    let state = open.library.state.clone();
                    self.open = Some(open);
                    return Ok(Reply::Opened { state });
                };
                // A dedicated owner stop preempts competing input. Disconnects
                // and queued host revocations still fail closed on both paths.
                let priority = matches!(frame.op, Host::StopWork);
                let reply = state.host(frame.op, || still_private(priority))?;
                // Input alone cannot extend a grant. Only a trusted host
                // interaction can refresh idle time, never absolute lifetime.
                state.expires = now()? + state.idle;
                if let Reply::Saved { .. } = &reply {
                    let mut saved = reply.clone();
                    if let Reply::Saved { replay, .. } = &mut saved {
                        *replay = true;
                    }
                    self.host.saved = Some(saved);
                }
                Ok(reply)
            }
            Channel::Input => {
                let frame = parse::<Input>(bytes, &self.session)?;
                if let Some(repeat) = self.input.accept(&frame)? {
                    return Ok(repeat);
                }
                self.open.as_mut().ok_or(Reason::Invalid)?.input(frame.op)
            }
        }
    }

    fn send(&self, channel: Channel, seq: u64, reply: Reply) -> io::Result<()> {
        wire::send(
            &io::stdin(),
            &Event {
                v: VERSION,
                session: self.session.clone(),
                channel,
                seq,
                reply,
            },
        )
    }
    fn run(mut self) -> io::Result<()> {
        self.send(Channel::Host, 0, Reply::Hello)?;
        let mut check_by = 0;
        loop {
            let current = wire::millis()?;
            let mut until = self.start_by;
            if let Some(state) = self.open.as_mut() {
                until = state.deadline();
                if let Some(end) = state.due() {
                    if current >= end && current < until {
                        state.clear();
                        self.send(Channel::Host, 0, Reply::Cleared)?;
                        continue;
                    }
                    until = until.min(end);
                }
                // While the owner has a private card on a surface, withdraw
                // it if another surface changes the underlying project. There
                // is no open transaction between checks. Confirmation always
                // makes its own synchronous check, independent of this timer.
                if state.displayed_until.is_some() && current < until && current >= check_by {
                    if let Err(reason) = state.library.target() {
                        return self.send(Channel::Host, 0, Reply::Closed { reason });
                    }
                    check_by = current + 500;
                }
            }
            if current >= until {
                return self.send(
                    Channel::Host,
                    0,
                    Reply::Closed {
                        reason: Reason::Expired,
                    },
                );
            }
            let ready = match peers((until - current).min(250) as i32) {
                Ok(v) => v,
                Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                Err(_) => {
                    let _ = self.send(
                        Channel::Host,
                        0,
                        Reply::Closed {
                            reason: Reason::OutputLost,
                        },
                    );
                    return Ok(());
                }
            };
            // Favor the control channel even when the adapter is flooding us.
            let (from, raw) = if ready[0].revents != 0 {
                (Channel::Host, wire::receive(&io::stdin())?)
            } else if ready[1].revents != 0 {
                (Channel::Input, wire::receive(&io::stdout())?)
            } else {
                continue;
            };
            let Some(bytes) = raw else {
                continue;
            };
            let reply = self.next(from, &bytes).unwrap_or_else(fail);
            let seq = match from {
                Channel::Host => self.host.seq,
                Channel::Input => self.input.seq,
            };
            let done = matches!(reply, Reply::Closed { .. });
            self.send(from, seq, reply)?;
            if done {
                return Ok(());
            }
        }
    }
}
pub(super) fn run() -> io::Result<()> {
    if check_socket(io::stdin().as_raw_fd())? == check_socket(io::stdout().as_raw_fd())? {
        return Err(ErrorKind::PermissionDenied.into());
    }
    // Enforce the input-only boundary in the kernel before any output, even
    // if a future library accidentally writes to stdout. If a caller supplied
    // opposite ends of one pair, the host fd now reports peer shutdown too.
    // SAFETY: shutdown borrows a checked socket. It does not release the fd.
    if unsafe { libc::shutdown(1, libc::SHUT_WR) } != 0 {
        return Err(io::Error::last_os_error());
    }
    peers(0)?;
    Broker {
        session: crate::protocol::nonce()?,
        host: Lane::default(),
        input: Lane::default(),
        open: None,
        start_by: wire::millis()? + 30_000,
    }
    .run()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_authority_from_input() {
        for input in [
            r#"{"action":"confirm","seal":"anything"}"#,
            r#"{"action":"status","private_output":true}"#,
            r#"{"action":"status","action":"status"}"#,
            r#"{"action":"run_role"}"#,
        ] {
            let raw =
                format!(r#"{{"v":1,"session":"s","seq":1,"op":{{"scope":"p","intent":{input}}}}}"#);
            assert!(parse::<Input>(raw.as_bytes(), "s").is_err());
        }
    }
}
