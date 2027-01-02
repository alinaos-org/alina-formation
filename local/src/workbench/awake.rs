//! Keeping the computer awake while a run works. The owner turns it on. Sleep
//! is held off only on mains power and only while work runs here. The hold is
//! a program of the service manager that ends when its input closes, so it
//! cannot outlive a worker that was lost. Closing a laptop's lid, a low
//! battery and the owner's own word still put the computer to sleep.
use super::{background, queue};
use crate::{Result, Store};
use rusqlite::{Connection, OpenFlags};
use std::{
    io::Write,
    path::Path,
    process::{Child, Command, Stdio},
    sync::mpsc::{self, RecvTimeoutError},
    thread::JoinHandle,
    time::Duration,
};

/// Work shorter than this needs no hold.
const FIRST: Duration = Duration::from_secs(1);
/// How soon a change of the setting or of the power is followed.
const AGAIN: Duration = Duration::from_secs(5);
const WHY: &str = "A Formation run is working.";

/// Holds off sleep, as far as its owner allows, until it is dropped.
pub(super) struct Guard {
    done: Option<mpsc::Sender<()>>,
    follows: Option<JoinHandle<()>>,
}

impl Guard {
    pub fn new() -> Self {
        let (done, wait) = mpsc::channel();
        let follows = std::thread::Builder::new()
            .spawn(move || {
                let mut hold = None::<Hold>;
                let mut pause = FIRST;
                while wait.recv_timeout(pause) == Err(RecvTimeoutError::Timeout) {
                    pause = AGAIN;
                    let wanted = wanted() && queue::plugged();
                    if wanted && !hold.as_mut().is_some_and(Hold::alive) {
                        hold = Hold::take().ok();
                    } else if !wanted {
                        hold = None;
                    }
                }
            })
            .ok();
        Self {
            done: Some(done),
            follows,
        }
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        self.done = None;
        if let Some(follows) = self.follows.take() {
            let _ = follows.join();
        }
    }
}

/// The setting as it is now. The work has its own connection, which may be
/// in the middle of something.
fn wanted() -> bool {
    let read = || -> Result<bool> {
        let db = Connection::open_with_flags(
            Store::private_root()?.join("workbench.sqlite3"),
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NOFOLLOW,
        )?;
        db.busy_timeout(Duration::from_secs(1))?;
        Ok(db.query_row("SELECT awake FROM queue_policy", [], |r| r.get(0))?)
    };
    read().unwrap_or(false)
}

struct Hold {
    /// Absent in a check, which notes the request and holds nothing.
    child: Option<Child>,
}

impl Hold {
    fn take() -> Result<Self> {
        if background::noted("inhibit idle:sleep")? {
            return Ok(Self { child: None });
        }
        let cat = background::program("cat").ok_or("There is no cat.")?;
        Ok(Self {
            child: Some(inhibit(&cat)?.stdin(Stdio::piped()).spawn()?),
        })
    }

    fn alive(&mut self) -> bool {
        self.child
            .as_mut()
            .is_none_or(|c| matches!(c.try_wait(), Ok(None)))
    }
}

impl Drop for Hold {
    fn drop(&mut self) {
        let Some(mut child) = self.child.take() else {
            let _ = background::noted("release idle:sleep");
            return;
        };
        if let Some(mut input) = child.stdin.take() {
            let _ = input.flush();
        }
        // It ends with its input. The signal is for one that does not.
        for _ in 0..20 {
            if matches!(child.try_wait(), Ok(Some(_)) | Err(_)) {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let _ = child.kill();
        let _ = child.wait();
    }
}

fn inhibit(program: &Path) -> Result<Command> {
    let inhibit = background::program("systemd-inhibit")
        .ok_or("This computer has no service manager Formation can use.")?;
    let mut command = Command::new(inhibit);
    command
        .env_clear()
        .args(["--what=idle:sleep", "--mode=block", "--who=Formation"])
        .arg(format!("--why={WHY}"))
        .arg(program)
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    Ok(command)
}

/// Hold it off for an instant, so that whoever turns this on knows it works.
pub(super) fn sample() -> Result<()> {
    if background::noted("inhibit idle:sleep")? {
        background::noted("release idle:sleep")?;
        return Ok(());
    }
    let tried = || -> Result<bool> {
        let program = background::program("true").ok_or("There is no true.")?;
        Ok(inhibit(&program)?.stdin(Stdio::null()).status()?.success())
    };
    match tried() {
        Ok(true) => Ok(()),
        _ => Err("This computer does not let Formation keep it awake, so this stays off.".into()),
    }
}
