//! Low power holds a queued run back while any battery of the computer drains.
use super::{ledger, queue};
use crate::{Store, bench::*};
use rusqlite::params;
use sha2::{Digest, Sha256};
use std::{
    fs,
    process::Command,
    time::{Duration, Instant},
};

const CHILD: &str = "FORMATION_BATTERY_CHILD";

#[test]
fn low_power_waits_if_one_drains() {
    if std::env::var_os(CHILD).is_none() {
        let supplies = [("Discharging", "", 10), ("Not charging", "", 20)];
        return apart("low_power_waits_if_one_drains", &supplies);
    }
    let (state, note) = queued_run();
    assert_eq!(note, "Waiting for power. The battery is at 20 percent.");
    assert_eq!(state, "queued");
}

#[test]
fn idle_batteries_do_not_wait() {
    if std::env::var_os(CHILD).is_none() {
        let supplies = [
            ("Charging", "", 10),
            ("Not charging", "", 20),
            ("Discharging", "Device", 5),
        ];
        return apart("idle_batteries_do_not_wait", &supplies);
    }
    let (state, note) = queued_run();
    assert_ne!(state, "queued", "{note}");
}

/// The environment names the room, so each case runs in a process of its own.
fn apart(name: &str, supplies: &[(&str, &str, u8)]) {
    let unique = format!("formation-{name}-{}", std::process::id());
    let home = std::env::temp_dir().join(unique);
    let _ = fs::remove_dir_all(&home);
    let power = home.join("room/sys/class/power_supply");
    for (number, (status, scope, percent)) in supplies.iter().enumerate() {
        let supply = power.join(format!("BAT{number}"));
        fs::create_dir_all(&supply).unwrap();
        let put = |file: &str, value: &str| fs::write(supply.join(file), value).unwrap();
        put("type", "Battery");
        put("scope", scope);
        put("status", status);
        put("capacity", &percent.to_string());
    }
    fs::create_dir_all(home.join("data")).unwrap();
    let (_, module) = module_path!().split_once("::").unwrap();
    let own = std::env::current_exe().unwrap();
    let done = Command::new(own)
        .arg(format!("{module}::{name}"))
        .arg("--exact")
        .env(CHILD, "1")
        .env("HOME", &home)
        .env("XDG_DATA_HOME", home.join("data"))
        .env("FORMATION_SYNTHETIC_ROOM", home.join("room"))
        .env("FORMATION_SYNTHETIC_SERVICES", home.join("services"))
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&done.stdout);
    let _ = fs::remove_dir_all(&home);
    let ran = done.status.success() && said.contains("1 passed");
    assert!(ran, "{said}");
}

/// Work a queue of one run that cannot open, and say how it was left.
fn queued_run() -> (String, String) {
    let mut store = Store::open().unwrap();
    let name = String::from("Battery");
    let made = crate::protocol::Command::CreateProject { name };
    store.project(made).unwrap();
    let project = store.active().unwrap();
    drop(store);

    let mut db = ledger().unwrap();
    let root = "/nonexistent/formation-checkout";
    db.execute(
        "INSERT INTO links VALUES(?1,?2,?3,0)",
        params![project, root, "c".repeat(40)],
    )
    .unwrap();
    let tool = format!("/nix/store/{}-tool", "a".repeat(32));
    let limits = Limits {
        seconds: 60,
        memory_mib: 256,
        tasks: 64,
        cpus: 1,
        output_kib: 64,
        disk_mib: 64,
    };
    let check = Check {
        look: None,
        name: "unit".into(),
        argv: vec!["true".into()],
        folder: String::new(),
        cache: Cache::Fresh,
        limits,
    };
    let runner = Runner {
        schema: RUNNER_SCHEMA.into(),
        path: vec![format!("{tool}/bin")],
        roots: vec![tool],
        env: Default::default(),
        files: Default::default(),
        modules: String::new(),
        checks: vec![check],
    };
    let body = serde_json::to_string(&runner).unwrap();
    let digest = format!("{:x}", Sha256::digest(&body));
    db.execute(
        "INSERT INTO runners VALUES(?1,1,?2,?3,0)",
        params![project, digest, body],
    )
    .unwrap();
    let policy = serde_json::to_string(&Policy::default()).unwrap();
    let advisor = Advisor {
        client: Client::Claude,
        model: String::new(),
    };
    let advisor = serde_json::to_string(&advisor).unwrap();
    db.execute(
        "INSERT INTO queue(project,goal,policy,advisor,created,changed)
         VALUES(?1,'Add triple.',?2,?3,0,0)",
        params![project, policy, advisor],
    )
    .unwrap();

    // A run that waits stays queued, so pause once the queue has decided.
    let other = ledger().unwrap();
    let watcher = std::thread::spawn(move || {
        let until = Instant::now() + Duration::from_secs(60);
        let moved = "SELECT state<>'queued' OR note<>'' FROM queue";
        while Instant::now() < until {
            let seen = other.query_row(moved, [], |r| r.get::<_, bool>(0));
            if seen.unwrap() {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let pause = "UPDATE queue_policy SET paused=1";
        other.execute(pause, []).unwrap();
    });
    queue::work(&mut db, &mut |_| {}).unwrap();
    watcher.join().unwrap();
    let column = |sql: &str| db.query_row(sql, [], |r| r.get::<_, String>(0)).unwrap();
    let state = column("SELECT state FROM queue");
    let note = column("SELECT note FROM queue");
    (state, note)
}
