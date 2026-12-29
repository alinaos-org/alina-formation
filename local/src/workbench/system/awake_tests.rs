//! The health report just after going on by itself is turned on, on a computer
//! that has been awake for days. The report runs in a process of its own, with
//! its own folders and a clock this file can move.
use super::super::handle;
use crate::bench::{Action, Need, View};
use std::{
    env, fs,
    os::unix::fs::DirBuilderExt,
    process::Command,
    sync::atomic::{AtomicI64, Ordering},
};

const CHILD: &str = "FORMATION_TEST_AWAKE";
/// Seconds added to how long the computer has been awake.
static AWAKE: AtomicI64 = AtomicI64::new(0);
/// Seconds added to the time of day.
static WALL: AtomicI64 = AtomicI64::new(0);

/// Stands in for the C library's clock in the test program. Nothing is added
/// unless the test below asks for it in its own process.
#[unsafe(no_mangle)]
unsafe extern "C" fn clock_gettime(clock: libc::clockid_t, at: *mut libc::timespec) -> libc::c_int {
    // SAFETY: the caller gives one value to fill, as to the C library.
    let done = unsafe { libc::syscall(libc::SYS_clock_gettime, clock, at) };
    if done == 0 {
        let more = match clock {
            libc::CLOCK_REALTIME => &WALL,
            libc::CLOCK_MONOTONIC | libc::CLOCK_BOOTTIME => &AWAKE,
            _ => return 0,
        };
        // SAFETY: the call above filled it.
        unsafe { (*at).tv_sec += more.load(Ordering::SeqCst) };
    }
    done as libc::c_int
}

fn ask(action: Action) -> View {
    handle(action, &mut |_| {}).unwrap()
}

fn background() -> Need {
    let View::Health { needs, .. } = ask(Action::Health) else {
        panic!("not a health report");
    };
    needs.into_iter().find(|n| n.key == "background").unwrap()
}

fn turned_on_just_now() {
    // Three days awake before anyone turns it on.
    AWAKE.store(3 * 86_400, Ordering::SeqCst);
    ask(Action::SetBackground { on: true });
    let new = background();
    assert!(new.detail.starts_with("It is on"), "{}", new.detail);
    assert!(!new.detail.contains("for hours"), "{}", new.detail);
    assert!(new.done, "{}", new.detail);
    // Three more hours awake, and the timer never came.
    AWAKE.fetch_add(3 * 3600, Ordering::SeqCst);
    WALL.fetch_add(3 * 3600, Ordering::SeqCst);
    let late = background();
    assert!(
        late.detail.contains("has not started it for hours"),
        "{}",
        late.detail
    );
    assert!(!late.done);
}

#[test]
fn a_timer_just_turned_on_is_not_late() {
    if env::var_os(CHILD).is_some() {
        turned_on_just_now();
        return;
    }
    let root = env::temp_dir().join(format!("formation-awake-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let data = root.join("data");
    let profile = data.join("formation");
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&profile)
        .unwrap();
    let name = module_path!().split_once("::").unwrap().1;
    let done = Command::new(env::current_exe().unwrap())
        .arg(format!("{name}::a_timer_just_turned_on_is_not_late"))
        .args(["--exact", "--nocapture", "--test-threads=1"])
        .env(CHILD, "1")
        .env("HOME", &root)
        .env("XDG_DATA_HOME", &data)
        .env("FORMATION_SYNTHETIC_SERVICES", root.join("services"))
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&done.stdout);
    let wrong = String::from_utf8_lossy(&done.stderr);
    let _ = fs::remove_dir_all(&root);
    assert!(done.status.success(), "{said}{wrong}");
    assert!(said.contains("1 passed"), "{said}{wrong}");
}
