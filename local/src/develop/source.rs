//! A folder is a transient, explicitly named input. Only ordinary text can
//! cross into a handoff. Directory contents and local paths stay out of it.
use super::*;
use std::{
    fs::{self, File},
    os::fd::AsRawFd,
    os::unix::{fs::MetadataExt, fs::OpenOptionsExt},
    path::{Component, Path, PathBuf},
};

const ENTRIES: usize = 40;
const SCAN_LIMIT: usize = 12_000;
const MAX: u64 = 1024 * 1024;
const LINES: usize = 48;
const PAGE: usize = 24_576;
const DENIED: &str =
    "Choose a project folder or regular text file outside hidden, generated and private locations.";

pub(super) fn control(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{200e}' | '\u{200f}' | '\u{061c}')
}

fn safe_component(part: &str) -> bool {
    if part.starts_with('.') || part.trim() != part || part.is_empty() || part.chars().any(control)
    {
        return false;
    }
    let s = part.to_lowercase();
    if matches!(
        s.as_str(),
        "node_modules"
            | "target"
            | "id_rsa"
            | "id_ed25519"
            | "id_dsa"
            | "id_ecdsa"
            | "__pycache__"
            | "keyrings"
            | "cookies"
            | "netrc"
            | "known_hosts"
            | "authorized_keys"
    ) {
        return false;
    }
    if s.split(['.', '-', '_']).any(|p| {
        matches!(
            p,
            "credentials"
                | "credential"
                | "secrets"
                | "secret"
                | "password"
                | "passwords"
                | "passwd"
                | "token"
                | "tokens"
                | "keychain"
                | "auth"
                | "apikey"
                | "privatekey"
        )
    }) {
        return false;
    }
    !matches!(
        s.rsplit('.').next(),
        Some(
            "pem"
                | "pfx"
                | "key"
                | "jks"
                | "p12"
                | "der"
                | "sqlite"
                | "sqlite3"
                | "db"
                | "env"
                | "kdbx"
                | "keystore"
                | "ppk"
        )
    )
}

fn valid_path(p: &Path) -> bool {
    p.as_os_str().len() < 4096
        && p.components().all(|c| match c {
            Component::Normal(s) => s.to_str().is_some_and(safe_component),
            Component::RootDir => true,
            _ => false,
        })
}

fn safe_absolute(p: &Path) -> Result<()> {
    if !p.is_absolute()
        || !valid_path(p)
        || [
            "/proc",
            "/dev",
            "/sys",
            "/etc",
            "/run",
            "/var",
            "/boot",
            "/root",
            "/nix/store",
        ]
        .iter()
        .any(|q| p.starts_with(q))
        || p.starts_with(Store::root()?.canonicalize()?)
        || p.canonicalize().map_err(|_| DENIED)?.as_os_str() != p.as_os_str()
    {
        return Err(DENIED.into());
    }
    Ok(())
}

pub(super) fn root(s: &str) -> Result<PathBuf> {
    let path = PathBuf::from(s.trim_end_matches('/'));
    safe_absolute(&path)?;
    if path.parent().is_none_or(|p| p == Path::new("/"))
        || !path.is_dir()
        // A Git status query exposes the selected tree to an isolated Git.
        // Never include Formation's own directory via an ancestor selection.
        || Store::root()?.canonicalize()?.starts_with(&path)
        || std::env::var_os("HOME").is_some_and(|home| Path::new(&home).starts_with(&path))
    {
        return Err("Select a specific project, outside the Formation data directory.".into());
    }
    Ok(path)
}

pub(super) fn pinned(path: &Path, directory: bool) -> Result<File> {
    let f = File::options()
        .read(true)
        .custom_flags(
            libc::O_NOFOLLOW | libc::O_NONBLOCK | if directory { libc::O_DIRECTORY } else { 0 },
        )
        .open(path)
        .map_err(|_| DENIED)?;
    let meta = f.metadata()?;
    let location = fs::read_link(format!("/proc/self/fd/{}", f.as_raw_fd()))?;
    if location.as_os_str() != path.as_os_str()
        || !(if directory {
            meta.is_dir()
        } else {
            meta.is_file() && meta.nlink() == 1
        })
    {
        return Err(DENIED.into());
    }
    Ok(f)
}

fn relative(r: &str) -> Result<&Path> {
    let p = Path::new(r);
    if p.is_absolute()
        || !valid_path(p)
        || p.components().collect::<PathBuf>().as_os_str() != p.as_os_str()
    {
        Err("Use a relative path within the selected project.".into())
    } else {
        Ok(p)
    }
}

fn entry(root: &Path, name: &str, status: Option<String>) -> Option<Entry> {
    let rel = relative(name).ok()?;
    let file = root.join(rel);
    if file.as_os_str().len() >= 4096 {
        return None;
    }
    // Inspect the object via its descriptor. Never read a FIFO or a device.
    // Check the resolved chain before using names from a Git index.
    let handle = File::options()
        .read(true)
        .custom_flags(libc::O_PATH | libc::O_NOFOLLOW)
        .open(&file)
        .ok()?;
    let actual = fs::read_link(format!("/proc/self/fd/{}", handle.as_raw_fd())).ok()?;
    if actual.as_os_str() != file.as_os_str() {
        return None;
    }
    let meta = handle.metadata().ok()?;
    if !(meta.is_dir() || (meta.is_file() && meta.nlink() == 1 && meta.len() <= MAX)) {
        return None;
    }
    Some(Entry {
        relative: name.to_owned(),
        directory: meta.is_dir(),
        bytes: meta.len(),
        status,
    })
}

pub(super) fn list(mut at: Location) -> Result<Listing> {
    let base = root(&at.root)?;
    if at.filter.chars().any(control) || at.filter.len() > 192 {
        return Err("Use a short file name filter.".into());
    }
    let pattern = at.filter.to_lowercase();
    let folder = relative(&at.relative)?;
    let mut entries = vec![];
    let mut skipped = 0;
    let mut seen = 0;
    let mut push = |name: Option<&str>, status: Option<String>| -> Result<()> {
        seen += 1;
        if seen > SCAN_LIMIT {
            return Err("Too many items. Choose a smaller project folder.".into());
        }
        let Some(name) = name else {
            skipped += 1;
            return Ok(());
        };
        if !name.to_lowercase().contains(&pattern) {
            return Ok(());
        }
        match entry(&base, name, status) {
            Some(e) => entries.push(e),
            None => skipped += 1,
        }
        Ok(())
    };
    if at.changes {
        if !folder.as_os_str().is_empty() {
            return Err("Review changes from the project root.".into());
        }
        let changes = git::changes(&base)?;
        for (name, status) in &changes {
            push(Some(name), Some(status.clone()))?;
        }
    } else {
        let dir = if at.relative.is_empty() {
            base.clone()
        } else {
            base.join(folder)
        };
        safe_absolute(&dir)?;
        let handle = pinned(&dir, true)?;
        let reader = fs::read_dir(format!("/proc/self/fd/{}", handle.as_raw_fd()))?;
        for item in reader {
            let item = item?;
            let child = folder.join(item.file_name());
            push(child.to_str(), None)?;
        }
    }
    entries.sort_by_cached_key(|e| (!e.directory, e.relative.to_lowercase(), e.relative.clone()));
    let total = entries.len();
    at.offset = at.offset.min(total.saturating_sub(1)) / ENTRIES * ENTRIES;
    let entries = entries.into_iter().skip(at.offset).take(ENTRIES).collect();
    Ok(Listing {
        at,
        entries,
        total,
        skipped,
    })
}

pub(super) fn content(
    path: &Path,
    repo: Option<&str>,
) -> Result<(snapshot::ReadSpan, SourceProof)> {
    safe_absolute(path)?;
    let mut part = snapshot::read_source(path.to_str().ok_or(DENIED)?)?;
    let change = if let Some(dir) = repo {
        let base = root(dir)?;
        let rel = path
            .strip_prefix(&base)
            .map_err(|_| "Choose a file from this project.")?;
        let name = rel.to_str().ok_or(DENIED)?;
        if name.is_empty() {
            return Err(DENIED.into());
        }
        let text = git::diff(&base, name, &part.text)?;
        let info = ChangeProof {
            root: dir.to_string(),
            sha256: snapshot::hash(text.as_bytes()),
        };
        part.text = text;
        Some(info)
    } else {
        None
    };
    if part
        .text
        .chars()
        .any(|c| control(c) && !matches!(c, '\t' | '\r' | '\n'))
        || part.text.replace("\r\n", "").contains('\r')
    {
        return Err("Select readable source without escape or direction controls.".into());
    }
    let proof = SourceProof {
        sha256: part.span.sha256.clone(),
        change,
    };
    Ok((part, proof))
}

pub(super) fn read(mut query: FileQuery) -> Result<SourcePage> {
    let base = root(&query.root)?;
    let path = base.join(relative(&query.relative)?);
    let (part, proof) = content(&path, query.changes.then_some(query.root.as_str()))?;
    let lines: Vec<_> = part.text.split_inclusive('\n').collect();
    let total = lines.len();
    if query.first == 0 || query.first > total {
        return Err(format!("Choose a line between 1 and {total}.").into());
    }
    if !query.find.is_empty() {
        if query.find.len() > 192 || query.find.chars().any(control) {
            return Err("Use a short piece of text.".into());
        }
        let pattern = query.find.to_lowercase();
        let start = query.first - 1;
        let pos = (start..total)
            .chain(0..start)
            .find(|&i| lines[i].to_lowercase().contains(&pattern))
            .ok_or("No match in this file.")?;
        query.first = pos + 1;
    }
    let mut text = String::new();
    let mut last = query.first - 1;
    let mut end = query.first;
    for line in lines[query.first - 1..].iter().take(LINES) {
        if text.len() + line.len() > PAGE {
            break;
        }
        last += 1;
        text.push_str(line);
        if text.len() <= 1900 && last < query.first + 14 {
            end = last;
        }
    }
    if text.is_empty() {
        return Err("This line is too long to display. Jump to a shorter line.".into());
    }
    let suggested = [query.first, end];
    Ok(SourcePage {
        query,
        proof,
        total,
        text,
        last,
        suggested,
    })
}

pub(super) fn selected(choice: &FileChoice) -> Result<snapshot::ReadSpan> {
    let expected = choice.proof.as_ref();
    let changes = expected
        .and_then(|s| s.change.as_ref())
        .map(|c| c.root.as_str());
    let (mut part, proof) = if let Some(edit) = &choice.proposal {
        let root = changes.ok_or("Missing proposed change origin.")?;
        let (mut part, mut proof) = content(Path::new(&choice.path), None)?;
        let data = patch::generate(root, &choice.path, &part.text, edit)?;
        proof.change = Some(ChangeProof {
            root: root.to_owned(),
            sha256: snapshot::hash(data.hunk.as_bytes()),
        });
        part.text = data.hunk;
        (part, proof)
    } else {
        content(Path::new(&choice.path), changes)?
    };
    if expected.is_some_and(|e| {
        e.sha256 != proof.sha256
            || e.change.as_ref().map(|c| &c.sha256) != proof.change.as_ref().map(|c| &c.sha256)
    }) {
        return Err(
            "The selected source has changed. Reopen the file and review the current lines.".into(),
        );
    }
    let [first, last] = choice.lines;
    if first == 0 || first > last || last > part.text.split_inclusive('\n').count() {
        return Err(
            "Invalid line selection. Use an inclusive range within the file or diff.".into(),
        );
    }
    part.text = part
        .text
        .split_inclusive('\n')
        .skip(first - 1)
        .take(last - first + 1)
        .collect();
    Ok(part)
}
