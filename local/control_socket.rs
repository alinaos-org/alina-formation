//! Linux transport for the interaction process. One JSON object per message,
//! no reassembly or unbounded reads. Both endpoints close on exec by default.
use crate::control::MAX_FRAME;
use std::{
    io,
    os::fd::{AsRawFd, RawFd},
};

pub fn send(socket: &impl AsRawFd, value: &impl serde::Serialize) -> io::Result<()> {
    let bytes = serde_json::to_vec(value)?;
    if bytes.len() > MAX_FRAME {
        return Err(io::ErrorKind::InvalidData.into());
    }
    // SAFETY: The buffer lives through send. No signal or blocking wait on a lost peer.
    let n = unsafe {
        libc::send(
            socket.as_raw_fd(),
            bytes.as_ptr().cast(),
            bytes.len(),
            libc::MSG_NOSIGNAL | libc::MSG_DONTWAIT,
        )
    };
    if n < 0 {
        Err(io::Error::last_os_error())
    } else if n as usize != bytes.len() {
        Err(io::ErrorKind::WriteZero.into())
    } else {
        Ok(())
    }
}

pub fn receive(socket: &impl AsRawFd) -> io::Result<Option<Vec<u8>>> {
    let mut bytes = vec![0u8; MAX_FRAME + 1];
    // SAFETY: The kernel can write at most the supplied capacity. An extra byte
    // detects truncation without ever accepting a prefix as a complete command.
    let n = unsafe {
        libc::recv(
            socket.as_raw_fd(),
            bytes.as_mut_ptr().cast(),
            bytes.len(),
            libc::MSG_DONTWAIT,
        )
    };
    if n < 0 {
        let err = io::Error::last_os_error();
        if err.kind() == io::ErrorKind::WouldBlock {
            return Ok(None);
        }
        return Err(err);
    }
    if n as usize > MAX_FRAME {
        return Err(io::ErrorKind::InvalidData.into());
    }
    if n == 0 {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    bytes.truncate(n as usize);
    Ok(Some(bytes))
}

pub fn poll(fd: RawFd) -> libc::pollfd {
    libc::pollfd {
        fd,
        events: libc::POLLIN | libc::POLLRDHUP,
        revents: 0,
    }
}

pub fn wait(list: &mut [libc::pollfd], ms: i32) -> io::Result<()> {
    // SAFETY: poll receives exactly the initialized entries in this slice.
    let n = unsafe { libc::poll(list.as_mut_ptr(), list.len() as libc::nfds_t, ms) };
    if n < 0 {
        return Err(io::Error::last_os_error());
    }
    if list.iter().any(|p| p.revents & !libc::POLLIN != 0) {
        return Err(io::ErrorKind::BrokenPipe.into());
    }
    Ok(())
}

/// Expire a private session across machine suspend as well as idle time.
pub fn millis() -> io::Result<u64> {
    let mut t = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: clock_gettime writes to one valid timespec.
    if unsafe { libc::clock_gettime(libc::CLOCK_BOOTTIME, &mut t) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(t.tv_sec as u64 * 1000 + t.tv_nsec as u64 / 1_000_000)
}
