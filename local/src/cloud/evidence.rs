//! Check only three operator-selected artifacts. Never render a downloaded
//! image, unpack code, run a tool, deserialize a result bundle or save a path.
use crate::{Result, environment::Receipt, snapshot::hash};
use std::{
    fs::File,
    io::Read,
    os::{fd::AsRawFd, unix::fs::OpenOptionsExt},
    path::{Component, Path},
};

fn read_at(root: &File, filename: &str, limit: u64) -> Result<Vec<u8>> {
    let file = File::options()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(format!("/proc/self/fd/{}/{}", root.as_raw_fd(), filename))?;
    let meta = file.metadata()?;
    if !meta.is_file() || meta.len() > limit || meta.len() == 0 {
        return Err("Invalid evidence file.".into());
    }
    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 != meta.len() {
        return Err("File changed.".into());
    }
    Ok(bytes)
}

pub fn matches(directory: &Path, receipt: &Receipt) -> Result<bool> {
    if !directory.is_absolute()
        || directory
            .components()
            .any(|part| part == Component::ParentDir)
    {
        return Ok(false);
    }
    let folder = File::options()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
        .open(directory)?;
    let returned: Receipt = serde_json::from_slice(&read_at(&folder, "receipt.json", 4096)?)?;
    if returned != *receipt {
        return Ok(false);
    }
    let summary = read_at(&folder, "summary.json", 1024 * 1024)?;
    let screen = read_at(&folder, "screen.png", 16 * 1024 * 1024)?;
    if Some(hash(&screen)) != receipt.screenshot_sha256
        || Some(hash(&summary)) != receipt.summary_sha256
    {
        return Ok(false);
    }
    let report: serde_json::Value = serde_json::from_slice(&summary)?;
    Ok(report["result"] == "Passed"
        && report["totalTestCount"] == 1
        && report["passedTests"] == 1
        && report["failedTests"] == 0
        && report["skippedTests"] == 0
        && screen.starts_with(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR")
        && screen.ends_with(b"\0\0\0\0IEND\xaeB\x60\x82"))
}
