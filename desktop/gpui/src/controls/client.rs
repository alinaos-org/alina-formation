//! The editor has no access to the general worker channel. Only user actions
//! can send the owner messages. A recognizer can submit an intent at most.
use crate::{control::*, control_socket as wire};
use std::{
    io::{self, ErrorKind},
    os::fd::{AsRawFd, FromRawFd, OwnedFd},
    process::{Child, Command, Stdio},
};

fn pair() -> io::Result<(OwnedFd, OwnedFd)> {
    let mut fds = [-1; 2];
    // SAFETY: socketpair initializes two distinct owned descriptors on success.
    // Command only inherits the endpoints explicitly mapped to stdin/stdout.
    unsafe {
        if libc::socketpair(
            libc::AF_UNIX,
            libc::SOCK_SEQPACKET | libc::SOCK_CLOEXEC,
            0,
            fds.as_mut_ptr(),
        ) != 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok((OwnedFd::from_raw_fd(fds[0]), OwnedFd::from_raw_fd(fds[1])))
    }
}

pub(super) struct Client {
    host: OwnedFd,
    input: OwnedFd,
    child: Option<Child>,
    session: String,
    owner_seq: u64,
    device_seq: u64,
    waiting: Option<(Channel, u64, u64)>,
    pub started: u64,
}

impl Client {
    pub fn start() -> io::Result<Self> {
        #[cfg(test)]
        if cfg!(test) {
            return super::window_tests::stand_in();
        }
        let (host, owner) = pair()?;
        let (input, device) = pair()?;
        let started = wire::millis()?;
        let child = Command::new(std::env::current_exe()?.with_file_name("formation-local"))
            .arg("--interaction")
            .env_clear()
            .envs(
                ["HOME", "XDG_DATA_HOME", "PATH", "SSH_AUTH_SOCK"]
                    .into_iter()
                    .chain(crate::bench::TOOL_FOLDERS)
                    .filter_map(|k| std::env::var_os(k).map(|v| (k, v))),
            )
            .current_dir("/")
            .stdin(Stdio::from(owner))
            .stdout(Stdio::from(device))
            .stderr(Stdio::null())
            .spawn()?;
        Ok(Self {
            host,
            input,
            child: Some(child),
            session: String::new(),
            owner_seq: 0,
            device_seq: 0,
            waiting: Some((Channel::Host, 0, started + 5000)),
            started,
        })
    }
    /// A client without a process, and the worker's ends of its two sockets.
    #[cfg(test)]
    pub fn paired() -> io::Result<(Self, OwnedFd, OwnedFd)> {
        let (host, owner) = pair()?;
        let (input, device) = pair()?;
        let started = wire::millis()?;
        let client = Self {
            host,
            input,
            child: None,
            session: String::new(),
            owner_seq: 0,
            device_seq: 0,
            waiting: Some((Channel::Host, 0, started + 5000)),
            started,
        };
        Ok((client, owner, device))
    }
    pub fn busy(&self) -> bool {
        self.waiting.is_some()
    }
    pub fn owner(&mut self, op: Host) -> io::Result<()> {
        self.owner_seq += 1;
        wire::send(
            &self.host,
            &Frame {
                v: VERSION,
                session: self.session.clone(),
                seq: self.owner_seq,
                op,
            },
        )?;
        self.waiting = Some((Channel::Host, self.owner_seq, wire::millis()? + 6000));
        Ok(())
    }
    pub fn intent(&mut self, state: &State, intent: Intent) -> io::Result<()> {
        // Check both ends before accepting fresh input after a window pause.
        // The broker permanently shuts down its input socket's write half
        // before hello. Watch that lane only for a full hangup or error.
        let mut send_only = wire::poll(self.input.as_raw_fd());
        send_only.events = 0;
        wire::wait(&mut [wire::poll(self.host.as_raw_fd()), send_only], 0)?;
        self.device_seq += 1;
        let op = Input {
            scope: state.scope.clone(),
            intent,
        };
        wire::send(
            &self.input,
            &Frame {
                v: VERSION,
                session: self.session.clone(),
                seq: self.device_seq,
                op,
            },
        )?;
        self.waiting = Some((Channel::Input, self.device_seq, wire::millis()? + 6000));
        Ok(())
    }
    pub fn read(&mut self) -> io::Result<Option<Reply>> {
        let current = wire::millis()?;
        if self.waiting.is_some_and(|(_, _, until)| current >= until)
            || current >= self.started + LIFE_SECONDS * 1000
        {
            return Err(ErrorKind::TimedOut.into());
        }
        let Some(raw) = wire::receive(&self.host)? else {
            return Ok(None);
        };
        let event: Event = serde_json::from_slice(&raw)?;
        let spontaneous = event.channel == Channel::Host
            && event.seq == 0
            && matches!(event.reply, Reply::Cleared | Reply::Closed { .. });
        if event.v != VERSION
            || (!self.session.is_empty() && event.session != self.session)
            || (!spontaneous
                && self
                    .waiting
                    .is_none_or(|(lane, n, _)| (lane, n) != (event.channel, event.seq)))
        {
            return Err(ErrorKind::InvalidData.into());
        }
        if self.session.is_empty() {
            if !matches!(event.reply, Reply::Hello) || event.session.len() != 32 {
                return Err(ErrorKind::InvalidData.into());
            }
            // Refuse a mismatched worker that has not disabled device output.
            if !matches!(wire::receive(&self.input),Err(e) if e.kind()==ErrorKind::UnexpectedEof) {
                return Err(ErrorKind::InvalidData.into());
            }
            self.session = event.session;
        }
        if !spontaneous {
            self.waiting = None;
        }
        Ok(Some(event.reply))
    }
    pub fn end(&mut self, reason: Host) {
        let _ = self.owner(reason);
        // Discard already queued bytes on both lanes when the route disappears.
        for socket in [&self.host, &self.input] {
            // SAFETY: shutdown leaves the owned descriptors valid for Drop.
            unsafe {
                libc::shutdown(socket.as_raw_fd(), libc::SHUT_RDWR);
            }
        }
    }
}
impl Drop for Client {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            std::thread::spawn(move || {
                for _ in 0..25 {
                    if matches!(child.try_wait(), Ok(Some(_))) {
                        return;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(20));
                }
                let _ = child.kill();
                let _ = child.wait();
            });
        }
    }
}
