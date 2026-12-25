// Same batch driver in both languages. Reject the first incorrect position.
use core::hint::black_box;

pub fn run() -> Option<u8> {
    let mut args = std::env::args().skip(1);
    let strategy = args.next()?;
    let lead = if strategy == "lead" {
        true
    } else if strategy == "wide" {
        false
    } else {
        return None;
    };
    let rounds = args.next()?.parse::<u32>().ok()?;
    if rounds == 0 || rounds > 1_000_000 {
        return None;
    }
    let mut cases = Vec::new();
    while let Some(row) = args.next() {
        if row.len() > 65536 || cases.len() == 1024 {
            return None;
        }
        let pos = args.next()?.parse::<usize>().ok()?;
        if pos > row.len() {
            return None;
        }
        let expected = if pos == row.len() { None } else { Some(pos) };
        cases.push((row, expected));
    }
    if cases.is_empty() {
        return None;
    }
    for _ in 0..rounds {
        for i in 0..cases.len() {
            let msg = black_box(cases[i].0.as_bytes());
            let found = super::search(msg, black_box(b'|'), lead);
            if black_box(found) != cases[i].1 {
                return Some(1);
            }
        }
    }
    Some(0)
}
