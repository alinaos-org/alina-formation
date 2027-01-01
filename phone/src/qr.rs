//! A QR code for a short text (ISO/IEC 18004, byte mode, error correction M,
//! versions 1 to 10), so a phone's camera can read a pairing link from a
//! terminal.

/// Error correction bytes in each block, and blocks, for versions 1 to 10.
const CORRECTION: [(usize, usize); 10] = [
    (10, 1),
    (16, 1),
    (26, 1),
    (18, 2),
    (24, 2),
    (16, 4),
    (18, 4),
    (22, 4),
    (22, 5),
    (26, 5),
];

struct Grid {
    size: usize,
    dark: Vec<bool>,
    /// Modules with a job of their own, which hold no data.
    fixed: Vec<bool>,
}

impl Grid {
    fn set(&mut self, x: usize, y: usize, dark: bool) {
        self.dark[y * self.size + x] = dark;
        self.fixed[y * self.size + x] = true;
    }
    fn at(&self, x: usize, y: usize) -> bool {
        self.dark[y * self.size + x]
    }
}

/// Bytes a version holds in all, data and correction.
fn capacity(version: usize) -> usize {
    let mut modules = (16 * version + 128) * version + 64;
    if version >= 2 {
        let marks = version / 7 + 2;
        modules -= (25 * marks - 10) * marks - 55;
        if version >= 7 {
            modules -= 36;
        }
    }
    modules / 8
}

/// Multiply in the field with the polynomial 0x11D.
fn times(a: u8, b: u8) -> u8 {
    (0..8).rev().fold(0_u8, |n, i| {
        let doubled = (n << 1) ^ if n & 0x80 != 0 { 0x1d } else { 0 };
        doubled ^ if b >> i & 1 != 0 { a } else { 0 }
    })
}

fn correction(data: &[u8], count: usize) -> Vec<u8> {
    let mut divisor = vec![0; count];
    divisor[count - 1] = 1;
    let mut root = 1;
    for _ in 0..count {
        for j in 0..count {
            divisor[j] = times(divisor[j], root);
            if j + 1 < count {
                divisor[j] ^= divisor[j + 1];
            }
        }
        root = times(root, 2);
    }
    let mut rest = vec![0; count];
    for byte in data {
        let factor = byte ^ rest.remove(0);
        rest.push(0);
        for (r, d) in rest.iter_mut().zip(&divisor) {
            *r ^= times(*d, factor);
        }
    }
    rest
}

/// The text with its length, padding and correction, in the order it is drawn.
fn stream(text: &[u8], version: usize) -> Option<Vec<u8>> {
    let (each, blocks) = CORRECTION[version - 1];
    let whole = capacity(version);
    let room = whole - each * blocks;
    let long = version >= 10;
    if text.len() + if long { 3 } else { 2 } > room {
        return None;
    }
    let mut bits: Vec<bool> = vec![];
    let mut put = |value: usize, count: usize| {
        bits.extend((0..count).rev().map(|i| value >> i & 1 != 0));
    };
    put(0b0100, 4);
    put(text.len(), if long { 16 } else { 8 });
    text.iter().for_each(|b| put((*b).into(), 8));
    bits.extend(std::iter::repeat_n(false, 4.min(room * 8 - bits.len())));
    bits.resize(bits.len().next_multiple_of(8), false);
    let mut data: Vec<u8> = bits
        .chunks(8)
        .map(|c| c.iter().fold(0, |n, b| n << 1 | u8::from(*b)))
        .collect();
    let pads = [0xec, 0x11].into_iter().cycle();
    data.extend(pads.take(room - data.len()).collect::<Vec<u8>>());

    // Earlier blocks are a byte shorter when they do not divide evenly.
    let short = room / blocks;
    let longer = room % blocks;
    let mut rest = &data[..];
    let parts: Vec<(&[u8], Vec<u8>)> = (0..blocks)
        .map(|i| {
            let (part, left) = rest.split_at(short + usize::from(i >= blocks - longer));
            rest = left;
            (part, correction(part, each))
        })
        .collect();
    let mut out = vec![];
    for i in 0..=short {
        out.extend(parts.iter().filter_map(|(d, _)| d.get(i)));
    }
    for i in 0..each {
        out.extend(parts.iter().map(|(_, c)| c[i]));
    }
    Some(out)
}

fn finder(g: &mut Grid, cx: usize, cy: usize) {
    let last = g.size as isize;
    for dy in -4_isize..=4 {
        for dx in -4_isize..=4 {
            let (x, y) = (cx as isize + dx, cy as isize + dy);
            if (0..last).contains(&x) && (0..last).contains(&y) {
                let ring = dx.abs().max(dy.abs());
                g.set(x as usize, y as usize, ring != 2 && ring != 4);
            }
        }
    }
}

fn marks(version: usize) -> Vec<usize> {
    if version == 1 {
        return vec![];
    }
    let (count, last) = (version / 7 + 2, version * 4 + 10);
    let step = (version * 4 + count * 2 + 1) / (count * 2 - 2) * 2;
    let mut all: Vec<usize> = (0..count - 1).map(|i| last - i * step).collect();
    all.push(6);
    all.reverse();
    all
}

/// Which mask was used, at both places that say so.
fn format(g: &mut Grid, mask: usize) {
    // Error correction M is 00, so the mask is the whole value.
    let rest = (0..10).fold(mask, |r, _| (r << 1) ^ ((r >> 9) * 0x537));
    let bits = (mask << 10 | rest) ^ 0x5412;
    let bit = |i: usize| bits >> i & 1 != 0;
    let size = g.size;
    for i in 0..6 {
        g.set(8, i, bit(i));
    }
    g.set(8, 7, bit(6));
    g.set(8, 8, bit(7));
    g.set(7, 8, bit(8));
    for i in 9..15 {
        g.set(14 - i, 8, bit(i));
    }
    for i in 0..8 {
        g.set(size - 1 - i, 8, bit(i));
    }
    for i in 8..15 {
        g.set(8, size - 15 + i, bit(i));
    }
    g.set(8, size - 8, true);
}

fn frame(version: usize) -> Grid {
    let size = version * 4 + 17;
    let mut g = Grid {
        size,
        dark: vec![false; size * size],
        fixed: vec![false; size * size],
    };
    for i in 0..size {
        g.set(6, i, i % 2 == 0);
        g.set(i, 6, i % 2 == 0);
    }
    finder(&mut g, 3, 3);
    finder(&mut g, size - 4, 3);
    finder(&mut g, 3, size - 4);
    let at = marks(version);
    for (i, x) in at.iter().enumerate() {
        for (j, y) in at.iter().enumerate() {
            let last = at.len() - 1;
            if matches!((i, j), (0, 0)) || (i, j) == (0, last) || (i, j) == (last, 0) {
                continue;
            }
            for dy in 0..5_usize {
                for dx in 0..5_usize {
                    let ring = dx.abs_diff(2).max(dy.abs_diff(2));
                    g.set(x + dx - 2, y + dy - 2, ring != 1);
                }
            }
        }
    }
    format(&mut g, 0);
    if version >= 7 {
        let rest = (0..12).fold(version, |r, _| (r << 1) ^ ((r >> 11) * 0x1f25));
        let bits = version << 12 | rest;
        for i in 0..18 {
            let dark = bits >> i & 1 != 0;
            let (a, b) = (size - 11 + i % 3, i / 3);
            g.set(a, b, dark);
            g.set(b, a, dark);
        }
    }
    g
}

fn masked(mask: usize, x: usize, y: usize) -> bool {
    (match mask {
        0 => (x + y) % 2,
        1 => y % 2,
        2 => x % 3,
        3 => (x + y) % 3,
        4 => (x / 3 + y / 2) % 2,
        5 => x * y % 2 + x * y % 3,
        6 => (x * y % 2 + x * y % 3) % 2,
        _ => ((x + y) % 2 + x * y % 3) % 2,
    }) == 0
}

/// How hard a pattern is to read: long runs, blocks and an uneven balance.
fn penalty(g: &Grid) -> usize {
    let n = g.size;
    let mut score = 0;
    for turned in [false, true] {
        for a in 0..n {
            let (mut run, mut last) = (0, None);
            for b in 0..n {
                let dark = if turned { g.at(a, b) } else { g.at(b, a) };
                run = if last == Some(dark) { run + 1 } else { 1 };
                last = Some(dark);
                score += match run {
                    5 => 3,
                    6.. => 1,
                    _ => 0,
                };
            }
        }
    }
    for y in 0..n - 1 {
        for x in 0..n - 1 {
            let c = g.at(x, y);
            if c == g.at(x + 1, y) && c == g.at(x, y + 1) && c == g.at(x + 1, y + 1) {
                score += 3;
            }
        }
    }
    let dark = g.dark.iter().filter(|d| **d).count();
    score + (dark * 20).abs_diff(n * n * 10) / (n * n) * 10
}

/// Rows of modules, dark ones true. `None` when the text is too long.
pub fn code(text: &str) -> Option<Vec<Vec<bool>>> {
    let (version, data) = (1..=10).find_map(|v| Some((v, stream(text.as_bytes(), v)?)))?;
    let base = frame(version);
    let size = base.size;
    let mut drawn = (0..8).map(|mask| {
        let mut g = Grid {
            size,
            dark: base.dark.clone(),
            fixed: base.fixed.clone(),
        };
        let mut bits = data
            .iter()
            .flat_map(|b| (0..8).rev().map(move |i| b >> i & 1 != 0));
        // Two columns at a time from the right, up and then down.
        let mut up = true;
        let mut right = size - 1;
        loop {
            for step in 0..size {
                let y = if up { size - 1 - step } else { step };
                for x in [right, right - 1] {
                    if !g.fixed[y * size + x] {
                        let bit = bits.next().unwrap_or(false);
                        g.dark[y * size + x] = bit ^ masked(mask, x, y);
                    }
                }
            }
            up = !up;
            right = match right {
                1 => break,
                // The column of the timing pattern is left out.
                8 => 5,
                n => n - 2,
            };
        }
        format(&mut g, mask);
        g
    });
    let first = drawn.next()?;
    let best = drawn.fold(first, |a, b| if penalty(&b) < penalty(&a) { b } else { a });
    Some(best.dark.chunks(size).map(<[bool]>::to_vec).collect())
}

/// The code for a terminal, two rows in each line. Light is drawn, so it
/// reads on a dark background, and a quiet edge surrounds it.
pub fn text(code: &[Vec<bool>]) -> Vec<String> {
    let size = code.len() + 4;
    let dark = |x: usize, y: usize| {
        let at = |n: usize| n.checked_sub(2);
        at(y)
            .and_then(|y| code.get(y))
            .zip(at(x))
            .and_then(|(row, x)| row.get(x))
            .copied()
            .unwrap_or(false)
    };
    (0..size)
        .step_by(2)
        .map(|y| {
            (0..size)
                .map(|x| match (dark(x, y), dark(x, y + 1)) {
                    (false, false) => '█',
                    (false, true) => '▀',
                    (true, false) => '▄',
                    (true, true) => ' ',
                })
                .collect()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_and_correction_follow_the_standard() {
        // Data bytes at level M, from table 7 of the standard.
        let room = [16, 28, 44, 64, 86, 108, 124, 154, 182, 216];
        for (i, want) in room.into_iter().enumerate() {
            let (each, blocks) = CORRECTION[i];
            assert_eq!(capacity(i + 1) - each * blocks, want, "{}", i + 1);
        }
        assert_eq!(marks(2), [6, 18]);
        assert_eq!(marks(7), [6, 22, 38]);
        assert_eq!(marks(10), [6, 28, 50]);
        // The example in annex I of the standard: 01234567 at 1-M.
        let data = [
            0x10, 0x20, 0x0c, 0x56, 0x61, 0x80, 0xec, 0x11, 0xec, 0x11, 0xec, 0x11, 0xec, 0x11,
            0xec, 0x11,
        ];
        assert_eq!(
            correction(&data, 10),
            [0xa5, 0x24, 0xd4, 0xc1, 0xed, 0x36, 0xc7, 0x87, 0x2c, 0x55]
        );
    }

    #[test]
    fn a_link_fits_and_a_long_text_does_not() {
        let link = code("https://computer.tail1234.ts.net:4717/#pair=ABCD-EFGH").unwrap();
        assert_eq!(link.len(), 33);
        assert_eq!(text(&link).len(), 19);
        assert!(code(&"x".repeat(213)).is_some() && code(&"x".repeat(214)).is_none());
    }
}
