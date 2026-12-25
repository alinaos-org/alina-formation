use formation::{MAX_FRAME, Session};
use std::io::{self, BufRead, Read, Write};

fn main() -> io::Result<()> {
    let mut session = Session::default();
    let mut input = io::stdin().lock();
    let mut out = io::stdout().lock();
    let mut bytes = Vec::new();
    loop {
        bytes.clear();
        if input
            .by_ref()
            .take(MAX_FRAME as u64 + 2)
            .read_until(b'\n', &mut bytes)?
            == 0
        {
            break;
        }
        if bytes.len() > MAX_FRAME && !bytes.ends_with(b"\n") {
            input.skip_until(b'\n')?;
        }
        if bytes.last() == Some(&b'\n') {
            bytes.pop();
        }
        let reply = session.handle(std::str::from_utf8(&bytes).unwrap_or(""));
        writeln!(out, "{reply}")?;
        out.flush()?;
    }
    Ok(())
}
