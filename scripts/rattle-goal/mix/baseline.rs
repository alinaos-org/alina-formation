#[path = "src/driver.rs"]
mod driver;

#[inline]
fn search(buf: &[u8], delim: u8, lead: bool) -> Option<usize> {
    if lead && !buf.is_empty() && buf[0] == delim {
        return Some(0);
    }
    memchr::memchr(delim, buf)
}

fn main() -> std::process::ExitCode {
    std::process::ExitCode::from(driver::run().unwrap_or(2))
}
