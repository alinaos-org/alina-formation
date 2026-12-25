//! A single-purpose, local stop for an already streaming worker. Never send
//! process IDs, client text or requests to an arbitrary model endpoint.
use super::*;
use crate::{Store, Update};
use std::{
    fs::{File, Permissions},
    os::{
        fd::AsRawFd,
        unix::{
            fs::{FileTypeExt, MetadataExt, PermissionsExt},
            net::UnixDatagram,
        },
    },
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::SyncSender,
    },
};

const PREFIX: &str = ".formation-stream-";
const STOP: &[u8] = b"stop current stream";
fn name(project: i64) -> String {
    format!("{PREFIX}{project}-")
}

struct Directory(File);
impl Directory {
    fn open() -> std::io::Result<Self> {
        let path = Store::root().map_err(|_| std::io::ErrorKind::NotFound)?;
        let dir = File::open(path)?;
        let meta = dir.metadata()?;
        // SAFETY: geteuid has no inputs.
        if !meta.is_dir() || meta.mode() & 0o077 != 0 || meta.uid() != unsafe { libc::geteuid() } {
            return Err(std::io::ErrorKind::PermissionDenied.into());
        }
        Ok(Self(dir))
    }
    // Keep sun_path short even in a deeply nested disposable profile.
    fn path(&self) -> PathBuf {
        PathBuf::from(format!("/proc/self/fd/{}", self.0.as_raw_fd()))
    }
    fn entries(&self, project: Option<i64>) -> std::io::Result<Vec<PathBuf>> {
        let mut entries = vec![];
        for entry in self.path().read_dir()? {
            let entry = entry?;
            let n = entry.file_name();
            let Some((id, nonce)) = n
                .to_str()
                .and_then(|s| s.strip_prefix(PREFIX))
                .and_then(|s| s.split_once('-'))
            else {
                continue;
            };
            let Ok(id) = id.parse::<i64>() else { continue };
            if id <= 0
                || project.is_some_and(|p| p != id)
                || nonce.len() != 32
                || !nonce.bytes().all(|b| b.is_ascii_hexdigit())
            {
                continue;
            }
            if entry.file_type()?.is_socket() && entry.metadata()?.uid() == self.0.metadata()?.uid()
            {
                entries.push(entry.path());
                if entries.len() > 32 {
                    return Err(std::io::ErrorKind::InvalidData.into());
                }
            }
        }
        Ok(entries)
    }
}

pub(super) struct Target(UnixDatagram);
impl Target {
    pub fn attach(project: i64) -> Answer<Option<Self>> {
        let dir = Directory::open().available()?;
        let entries = dir.entries(Some(project)).available()?;
        let mut target = None;
        for entry in entries {
            let sender = UnixDatagram::unbound().available()?;
            sender.set_nonblocking(true).available()?;
            match sender.connect(entry) {
                Ok(()) if target.is_none() => target = Some(Self(sender)),
                Err(e)
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::NotFound | std::io::ErrorKind::ConnectionRefused
                    ) => {}
                _ => return Err(Reason::Unavailable),
            }
        }
        Ok(target)
    }
    pub fn request(self) -> Answer<Reply> {
        // Connected to one socket inode. A later job cannot receive a delayed stop.
        match self.0.send(STOP) {
            Ok(n) if n == STOP.len() => Ok(Reply::StopRequested),
            _ => Err(Reason::Unavailable),
        }
    }
}

struct Address {
    _dir: Directory,
    path: PathBuf,
    inode: u64,
}
impl Drop for Address {
    fn drop(&mut self) {
        if self
            .path
            .symlink_metadata()
            .is_ok_and(|m| m.ino() == self.inode && m.file_type().is_socket())
        {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

pub(crate) struct Signal {
    wake: UnixDatagram,
    watcher: Option<std::thread::JoinHandle<()>>,
    _address: Address,
}
impl Signal {
    pub fn listen(
        db: &Store,
        thread: i64,
        flags: Arc<[AtomicBool; 4]>,
        control: SyncSender<Update>,
    ) -> crate::Result<Self> {
        let project: i64 =
            db.db
                .query_row("SELECT project FROM threads WHERE id=?", [thread], |r| {
                    r.get(0)
                })?;
        let dir = Directory::open()?;
        // This process holds the sole writer lease. Only remove orphaned
        // stream sockets in our reserved namespace, never symlinks or files.
        for old in dir.entries(None)? {
            let before = old.symlink_metadata()?;
            let probe = UnixDatagram::unbound()?;
            probe.set_nonblocking(true)?;
            if let Err(e) = probe.connect(&old)
                && e.kind() == std::io::ErrorKind::ConnectionRefused
                && old
                    .symlink_metadata()
                    .is_ok_and(|m| m.ino() == before.ino() && m.file_type().is_socket())
            {
                std::fs::remove_file(old)?;
            }
        }
        let path = dir
            .path()
            .join(format!("{}{}", name(project), crate::protocol::nonce()?));
        let socket = UnixDatagram::bind(&path)?;
        let inode = path.symlink_metadata()?.ino();
        let address = Address {
            _dir: dir,
            path,
            inode,
        };
        std::fs::set_permissions(&address.path, Permissions::from_mode(0o600))?;
        socket.set_nonblocking(true)?;
        let (wake, finish) = UnixDatagram::pair()?;
        let watcher = std::thread::Builder::new()
            .name("formation-stop".into())
            .spawn(move || {
                let mut list = [
                    wire::poll(finish.as_raw_fd()),
                    wire::poll(socket.as_raw_fd()),
                ];
                let mut bytes = [0u8; 64];
                while wire::wait(&mut list, -1).is_ok() {
                    if list[0].revents != 0 {
                        break;
                    }
                    if matches!(socket.recv(&mut bytes),Ok(n) if &bytes[..n]==STOP) {
                        for flag in flags.iter() {
                            flag.store(true, Ordering::Release);
                        }
                        let _ = control.try_send(Update::Stop(0));
                        break;
                    }
                }
            })?;
        Ok(Self {
            wake,
            watcher: Some(watcher),
            _address: address,
        })
    }
}
impl Drop for Signal {
    fn drop(&mut self) {
        let _ = self.wake.send(b"done");
        if let Some(thread) = self.watcher.take() {
            let _ = thread.join();
        }
    }
}
