//! The transferable application is a fixed build input. There is no project
//! walk, archive expansion, path parameter or interpolation of external text.
use crate::{
    Result,
    environment::{Outcome, Receipt, Run},
    snapshot::hash,
};
use base64::prelude::*;
use std::fmt::Write;

macro_rules! sample {
    ($($name:literal),+ $(,)?) => {
        &[$(($name, include_bytes!(concat!("../../iphone/", $name)))),+]
    };
}

pub const FILES: &[(&str, &[u8])] = sample![
    "PocketCheck/Checklist.swift",
    "PocketCheck/PocketCheckApp.swift",
    "PocketCheckUITests/ChecklistUITests.swift",
    "PocketCheck.xcodeproj/project.pbxproj",
    "PocketCheck.xcodeproj/xcshareddata/xcschemes/PocketCheck.xcscheme",
    "verify_mac.py",
];

pub fn fingerprint() -> String {
    let mut manifest = String::new();
    for (name, contents) in FILES {
        writeln!(manifest, "{}  {name}", hash(contents)).unwrap();
    }
    hash(manifest.as_bytes())
}

pub fn terminal(run: &Run) -> Result<String> {
    // No trailing newline. Terminal execution needs a separate action. Lines
    // stay well below the Darwin canonical input buffer. Verify every byte
    // before launching the bundled test runner, including the runner itself.
    if !valid_hex(&run.key.id, 32) || run.source != fingerprint() {
        return Err("Prepare this version of the SwiftUI trial again.".into());
    }
    let mut script = String::from(
        "python3 -I -B - <<'FORMATION_POCKET'\nimport base64,hashlib,sys,subprocess,tempfile,pathlib\nif sys.platform != 'darwin': raise SystemExit('macOS only')\nfiles = [\n",
    );
    for (name, data) in FILES {
        writeln!(script, "('{name}', base64.b64decode(")?;
        let encoded = BASE64_STANDARD.encode(data);
        for part in encoded.as_bytes().chunks(100) {
            writeln!(script, "b'{}'", std::str::from_utf8(part)?)?;
        }
        script.push_str(",validate=True)),\n");
    }
    writeln!(
        script,
        "]\nrequest = '{}'\nsource = '{}'",
        run.key.id, run.source
    )?;
    script.push_str(
        r#"manifest = ''.join(hashlib.sha256(b).hexdigest()+'  '+n+'\n' for n,b in files)
if hashlib.sha256(manifest.encode()).hexdigest() != source:
    raise SystemExit('Incomplete paste. No build attempted.')
root = pathlib.Path(tempfile.gettempdir()) / ('PocketCheck-' + request)
try:
    root.mkdir(mode=0o700)
except FileExistsError:
    raise SystemExit('Trial directory already exists. Check the first run before further action.')
print('Working directory:',root,flush=True)
for name,data in files:
    dest = root / name
    dest.parent.mkdir(parents=True, exist_ok=True)
    dest.write_bytes(data)
subprocess.run([sys.executable,'-I','-B','verify_mac.py','--request',request,'--source',source],cwd=root,check=True)
FORMATION_POCKET"#,
    );
    Ok(script)
}

pub fn valid_hex(s: &str, len: usize) -> bool {
    s.len() == len
        && s.bytes()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
}

fn version(text: &str) -> bool {
    (2..=3).contains(&text.split('.').count())
        && text
            .split('.')
            .all(|part| (1..=2).contains(&part.len()) && part.bytes().all(|b| b.is_ascii_digit()))
}

pub fn validate(run: &Run, r: &Receipt) -> Result<()> {
    let success = r.result == Outcome::Passed;
    let artifacts = match (&r.screenshot_sha256, &r.summary_sha256) {
        (Some(a), Some(b)) => success && a != b && valid_hex(a, 64) && valid_hex(b, 64),
        (None, None) => !success,
        _ => false,
    };
    if r.v != 1
        || r.request != run.key.id
        || r.source != run.source
        || !version(&r.ios)
        || r.ios
            .split('.')
            .next()
            .and_then(|s| s.parse::<u8>().ok())
            .is_none_or(|n| n < 17)
        || !version(&r.xcode)
        || !matches!(r.xcode.get(..4), Some("26.6" | "27.2"))
        || r.xcode.as_bytes().get(4).is_some_and(|b| *b != b'.')
        || !r.device.starts_with("iPhone ")
        || !(8..=39).contains(&r.device.len())
        || !(r.device.as_bytes()[7].is_ascii_digit()
            || r.device == "iPhone Air"
            || r.device == "iPhone SE"
            || r.device.starts_with("iPhone SE "))
        || !r
            .device
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b' ')
        || r.tests != u8::from(success)
        || !artifacts
    {
        return Err("The simulator receipt does not match this run and source.".into());
    }
    Ok(())
}
