//! The shared libraries compiled packages ask for. Python packages from an
//! index expect a few of them from the system, such as libstdc++, and Nix has
//! no such place. Elsewhere the loader finds them in `/usr` by itself. Formation reads the names from each compiled file and looks
//! only in the roots the check is already granted. No package code runs.
use crate::Result;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    os::unix::fs::FileExt,
    path::{Path, PathBuf},
};

#[cfg(target_arch = "x86_64")]
const MACHINE: u16 = 62;
#[cfg(target_arch = "aarch64")]
const MACHINE: u16 = 183;
#[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
const MACHINE: u16 = 0;
/// More than any real file has. A larger number is a damaged one.
const MANY: u64 = 4096;

fn word<const N: usize>(from: &[u8], at: usize) -> Option<u64> {
    let mut out = [0; 8];
    out[..N].copy_from_slice(from.get(at..at.checked_add(N)?)?);
    Some(u64::from_le_bytes(out))
}

/// The libraries a 64-bit file for this computer names. `None` for any other
/// file, and for one whose tables do not add up.
fn asks(file: &File) -> Option<Vec<String>> {
    let read = |at: u64, len: u64| {
        let mut out = vec![0; usize::try_from(len).ok()?];
        file.read_exact_at(&mut out, at).ok()?;
        Some(out)
    };
    let head = read(0, 64)?;
    if !head.starts_with(b"\x7fELF\x02\x01") || word::<2>(&head, 18)? != u64::from(MACHINE) {
        return None;
    }
    let (at, size, count) = (
        word::<8>(&head, 32)?,
        word::<2>(&head, 54)?,
        word::<2>(&head, 56)?,
    );
    if size != 56 || count > MANY {
        return None;
    }
    let table = read(at, size * count)?;
    // Kind, place in the file, address and length of each segment.
    let segments: Vec<[u64; 4]> = table
        .as_chunks::<56>()
        .0
        .iter()
        .map(|s| {
            Some([
                word::<4>(s, 0)?,
                word::<8>(s, 8)?,
                word::<8>(s, 16)?,
                word::<8>(s, 32)?,
            ])
        })
        .collect::<Option<_>>()?;
    let Some(&[_, at, _, len]) = segments.iter().find(|s| s[0] == 2) else {
        return Some(vec![]);
    };
    let entries = read(at, len.min(16 * MANY))?;
    let (mut names, mut strings) = (vec![], None);
    for e in entries.as_chunks::<16>().0 {
        match (word::<8>(e, 0)?, word::<8>(e, 8)?) {
            (0, _) => break,
            (1, name) => names.push(name),
            (5, place) => strings = Some(place),
            _ => {}
        }
    }
    if names.is_empty() {
        return Some(vec![]);
    }
    let strings = strings?;
    let &[_, at, start, _] = segments
        .iter()
        .find(|s| s[0] == 1 && s[2] <= strings && strings - s[2] < s[3])?;
    let base = at.checked_add(strings - start)?;
    names
        .into_iter()
        .map(|name| {
            let mut text = vec![0; 256];
            let n = file.read_at(&mut text, base.checked_add(name)?).ok()?;
            let end = text[..n].iter().position(|b| *b == 0)?;
            String::from_utf8(text[..end].to_vec()).ok()
        })
        .collect()
}

/// The numbers in a file name, so that 6.0.34 comes after 6.0.9.
fn age(path: &Path) -> Vec<u64> {
    path.file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default()
        .split(|c: char| !c.is_ascii_digit())
        .filter_map(|n| n.parse().ok())
        .collect()
}

pub(super) struct Found {
    /// A library's name, and where the grant already has it.
    pub have: BTreeMap<String, PathBuf>,
    pub missing: Vec<String>,
}

/// What the compiled files in a folder need and neither bring nor get from
/// the C library, looked up in the store paths of a grant.
pub(super) fn needed(folder: &Path, roots: &[String]) -> Result<Found> {
    let (mut asked, mut brought) = (BTreeSet::new(), BTreeSet::new());
    let mut folders = vec![folder.to_path_buf()];
    while let Some(at) = folders.pop() {
        for entry in fs::read_dir(at)? {
            let entry = entry?;
            if entry.file_type()?.is_dir() {
                folders.push(entry.path());
                continue;
            }
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            if !(name.ends_with(".so") || name.contains(".so.")) {
                continue;
            }
            // The packages hold only ordinary files and links among themselves.
            if entry.file_type()?.is_file()
                && let Some(names) = asks(&File::open(entry.path())?)
            {
                asked.extend(names);
            }
            brought.insert(name);
        }
    }
    // The last two are where other distributions keep them.
    let folders = [
        "lib".to_owned(),
        "lib64".to_owned(),
        format!("lib/{}-linux-gnu", std::env::consts::ARCH),
    ];
    let places: Vec<PathBuf> = roots
        .iter()
        .flat_map(|r| folders.iter().map(move |f| Path::new(r).join(f)))
        .collect();
    // The loader finds everything beside the C library by itself.
    let own: Vec<&PathBuf> = places
        .iter()
        .filter(|p| p.join("libc.so.6").exists())
        .collect();
    let mut found = Found {
        have: BTreeMap::new(),
        missing: vec![],
    };
    for name in asked.difference(&brought) {
        if name.is_empty() || name.contains('/') || own.iter().any(|p| p.join(name).exists()) {
            continue;
        }
        let best = places
            .iter()
            .filter_map(|p| p.join(name).canonicalize().ok())
            .filter(|p| {
                roots.iter().any(|r| p.starts_with(r))
                    && File::open(p).is_ok_and(|f| asks(&f).is_some())
            })
            .max_by_key(|p| age(p));
        match best {
            Some(at) => {
                found.have.insert(name.clone(), at);
            }
            None => found.missing.push(name.clone()),
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small file that names some libraries.
    fn library(names: &[&str]) -> Vec<u8> {
        let mut strings = vec![0u8];
        let mut entries: Vec<[u64; 2]> = vec![];
        for n in names {
            entries.push([1, strings.len() as u64]);
            strings.extend(n.as_bytes());
            strings.push(0);
        }
        // Loaded at an address that differs from the place in the file.
        let (table, load) = (64 + 2 * 56, 0x1000);
        let text = table + 16 * (names.len() as u64 + 2);
        entries.extend([[5, load + text], [0, 0]]);
        let whole = text + strings.len() as u64;
        let mut out = b"\x7fELF\x02\x01\x01".to_vec();
        out.resize(64, 0);
        out[18..20].copy_from_slice(&MACHINE.to_le_bytes());
        out[32] = 64;
        out[54] = 56;
        out[56] = 2;
        for (kind, at, len) in [(1u32, 0, whole), (2, table, text - table)] {
            let mut s = [0u8; 56];
            s[..4].copy_from_slice(&kind.to_le_bytes());
            s[8..16].copy_from_slice(&u64::to_le_bytes(at));
            s[16..24].copy_from_slice(&u64::to_le_bytes(load + at));
            s[32..40].copy_from_slice(&u64::to_le_bytes(len));
            out.extend(s);
        }
        out.extend(entries.iter().flatten().flat_map(|v| v.to_le_bytes()));
        out.extend(strings);
        out
    }

    #[test]
    fn only_what_is_missing_is_looked_up_in_the_grant() {
        let home = std::env::temp_dir().join(format!("formation-shared-{}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        let put = |at: &str, what: &[u8]| {
            let at = home.join(at);
            fs::create_dir_all(at.parent().unwrap()).unwrap();
            fs::write(at, what).unwrap();
        };
        let names = [
            "libc.so.6",
            "libm.so.6",
            "libown.so.1",
            "libz.so.1",
            "libGL.so.1",
            "libbad.so.1",
        ];
        put("packages/one/fast.so", &library(&names));
        put("packages/one.libs/libown.so.1", &library(&[]));
        put("packages/one/damaged.so", &library(&names)[..90]);
        put("packages/one/readme.so", b"not a library");
        put("c/lib/libc.so.6", &library(&[]));
        put("c/lib/libm.so.6", &library(&[]));
        put("old/lib/libz.so.1.9", &library(&[]));
        put("new/lib/libz.so.1.10", &library(&[]));
        put("new/lib/libbad.so.1", b"text");
        put("elsewhere/libGL.so.1", &library(&[]));
        for (from, to) in [
            ("old/lib/libz.so.1", "libz.so.1.9"),
            ("new/lib/libz.so.1", "libz.so.1.10"),
            // It leads out of the grant.
            ("new/lib/libGL.so.1", "../../elsewhere/libGL.so.1"),
        ] {
            std::os::unix::fs::symlink(to, home.join(from)).unwrap();
        }
        let home = home.canonicalize().unwrap();
        let roots: Vec<String> = ["c", "new", "old"]
            .iter()
            .map(|r| home.join(r).to_str().unwrap().to_owned())
            .collect();
        let found = needed(&home.join("packages"), &roots).unwrap();
        assert_eq!(
            found.have,
            BTreeMap::from([("libz.so.1".to_owned(), home.join("new/lib/libz.so.1.10"))])
        );
        assert_eq!(found.missing, ["libGL.so.1", "libbad.so.1"]);
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn a_damaged_file_never_stops_the_reader() {
        let at = std::env::temp_dir().join(format!("formation-damaged-{}", std::process::id()));
        let whole = library(&["libz.so.1"]);
        for cut in 0..whole.len() {
            fs::write(&at, &whole[..cut]).unwrap();
            asks(&File::open(&at).unwrap());
            let mut changed = whole.clone();
            changed[cut] ^= 0xff;
            fs::write(&at, changed).unwrap();
            asks(&File::open(&at).unwrap());
        }
        fs::write(&at, whole).unwrap();
        assert_eq!(asks(&File::open(&at).unwrap()).unwrap(), ["libz.so.1"]);
        fs::remove_file(at).unwrap();
    }
}
