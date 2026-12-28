//! Time that passed for a run, apart from the clock on the wall. A computer
//! that sleeps, or whose clock is set, moves that clock by itself. The time an
//! owner gives a shift is time to work, so those moves are left out of it.
use super::now;
use std::{
    collections::BTreeMap,
    sync::{Mutex, OnceLock},
    time::Instant,
};

/// Smaller differences come from rounding and from a clock being corrected.
const LEAST: i64 = 60;

static BEGAN: OnceLock<(i64, Instant)> = OnceLock::new();
/// What each run was already told.
static TOLD: Mutex<BTreeMap<String, i64>> = Mutex::new(BTreeMap::new());

/// Seconds the wall clock moved by itself since this worker began. This
/// kind of `Instant` stands still while the computer sleeps.
fn moved() -> i64 {
    let (wall, begun) = BEGAN.get_or_init(|| (now(), Instant::now()));
    now() - wall - begun.elapsed().as_secs() as i64
}

/// Begin to watch the clock.
pub(super) fn begin() {
    moved();
}

fn since(told: i64, moved: i64) -> i64 {
    if (moved - told).abs() < LEAST {
        0
    } else {
        moved - told
    }
}

/// How far the clock moved by itself since this run last settled it.
pub(super) fn unsettled(run: &str) -> i64 {
    let told = TOLD.lock().unwrap_or_else(|e| e.into_inner());
    since(told.get(run).copied().unwrap_or(0), moved())
}

/// The same, settled now. The caller writes it down.
pub(super) fn settle(run: &str) -> i64 {
    let by = unsettled(run);
    if by != 0 {
        forget(run);
    }
    by
}

/// Count for this run from now on only.
pub(super) fn forget(run: &str) {
    let now = moved();
    let mut told = TOLD.lock().unwrap_or_else(|e| e.into_inner());
    told.insert(run.to_owned(), now);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_real_move_of_the_clock_counts_and_only_once() {
        assert_eq!(since(0, 59), 0);
        assert_eq!(since(0, 28_800), 28_800);
        assert_eq!(since(28_800, 28_801), 0);
        assert_eq!(since(28_800, -3600), -32_400);
        begin();
        assert_eq!((unsettled("a"), settle("a"), settle("a")), (0, 0, 0));
    }
}
