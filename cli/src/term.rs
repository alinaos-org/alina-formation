//! What a person sees and answers. Text from projects and models is stripped
//! of control characters, so it cannot steer the terminal.
use crate::{
    wb,
    worker::{Fail, Res},
};
use std::{
    cell::Cell,
    io::{self, BufRead, IsTerminal, Write},
};

pub struct Term {
    pub json: bool,
    pub yes: bool,
    /// Standard output is a terminal that can redraw a line.
    lively: bool,
    color: bool,
    drawn: Cell<bool>,
}

/// Text with nothing in it that a terminal would act on.
pub fn clean(text: &str) -> String {
    text.chars()
        .filter(|c| matches!(c, '\n' | '\t') || !wb::hidden(*c))
        .collect()
}

/// The first line of a goal, short enough for a list.
pub fn brief(text: &str, most: usize) -> String {
    let line = clean(text.lines().next().unwrap_or_default());
    let line = line.trim();
    if line.chars().count() <= most {
        return line.into();
    }
    let short: String = line.chars().take(most.saturating_sub(1)).collect();
    format!("{}…", short.trim_end())
}

pub fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

impl Term {
    pub fn new(json: bool, yes: bool) -> Self {
        let set = |k: &str| std::env::var_os(k).is_some_and(|v| !v.is_empty());
        let dumb = std::env::var_os("TERM").is_none_or(|t| t == "dumb");
        let lively = !json && io::stdout().is_terminal() && !dumb;
        Self {
            json,
            yes,
            lively,
            color: lively && !set("NO_COLOR"),
            drawn: Cell::new(false),
        }
    }

    fn put(&self, text: &str) {
        self.quiet();
        let mut out = io::stdout().lock();
        // A reader that went away does not end the work.
        let _ = out.write_all(text.as_bytes()).and_then(|()| out.flush());
    }

    fn style(&self, code: &str, text: &str) -> String {
        if self.color {
            format!("\x1b[{code}m{text}\x1b[0m")
        } else {
            text.into()
        }
    }

    /// A line for a person. Nothing is written with --json.
    pub fn line(&self, text: &str) {
        if !self.json {
            self.put(&format!("{}\n", clean(text)));
        }
    }

    pub fn heading(&self, text: &str) {
        if !self.json {
            self.put(&format!("{}\n", self.style("1", &clean(text))));
        }
    }

    /// A line that starts with a mark. Its later lines are set in below it.
    pub fn mark(&self, mark: &str, text: &str) {
        if self.json {
            return;
        }
        let color = match mark {
            "✓" => "32",
            "✗" | "!" => "33",
            _ => "2",
        };
        let text = clean(text).replace('\n', "\n    ");
        self.put(&format!("  {} {text}\n", self.style(color, mark)));
    }

    /// The command to type next.
    pub fn next(&self, what: &str, command: &str) {
        if !self.json {
            let command = self.style("36", &clean(command));
            self.put(&format!("  {}  {command}\n", clean(what)));
        }
    }

    /// One line that is drawn over by the next, on a terminal only.
    pub fn live(&self, text: &str) {
        if !self.lively {
            return;
        }
        let line = self.style("2", &brief(text, 76));
        let mut out = io::stdout().lock();
        let _ = write!(out, "\r\x1b[K  {line}").and_then(|()| out.flush());
        self.drawn.set(true);
    }

    /// A code for a camera, on a terminal only. It reads the same on a light
    /// and a dark one.
    pub fn code(&self, rows: &[&str]) {
        if !self.lively {
            return;
        }
        for row in rows {
            let row = self.style("38;5;231;48;5;16", &clean(row));
            self.put(&format!("  {row}\n"));
        }
    }

    fn quiet(&self) {
        if self.drawn.replace(false) {
            let _ = io::stdout().lock().write_all(b"\r\x1b[K");
        }
    }

    /// Bytes as they are, for a file or a pipe. A terminal gets clean text.
    pub fn raw(&self, text: &str) {
        if io::stdout().is_terminal() {
            self.put(&clean(text));
        } else {
            self.put(text);
        }
    }

    /// One JSON line, with --json only.
    pub fn event(&self, event: &impl serde::Serialize) {
        if self.json
            && let Ok(line) = serde_json::to_string(event)
        {
            self.put(&format!("{line}\n"));
        }
    }

    pub fn view(&self, say: &str, view: wb::View) {
        self.event(&wb::Event::View {
            v: wb::VERSION,
            say: say.into(),
            view: Box::new(view),
        });
    }

    /// Whether a question can be put to somebody.
    pub fn asks(&self) -> bool {
        !self.json && io::stdin().is_terminal()
    }

    /// Ask for a yes. Without a person to ask, only --yes is one.
    pub fn agreed(&self, question: &str) -> Res<bool> {
        self.quiet();
        if self.yes {
            self.line(question);
            return Ok(true);
        }
        if !self.asks() {
            return Err(Fail::usage(format!(
                "{} Nothing was done. Add --yes to confirm.",
                clean(question)
            )));
        }
        let answer = self.answer(&format!("{question} [y/N] "))?;
        Ok(matches!(answer.to_lowercase().as_str(), "y" | "yes"))
    }

    /// The same, where no ends the command.
    pub fn confirm(&self, question: &str) -> Res<()> {
        if self.agreed(question)? {
            Ok(())
        } else {
            Err(Fail::new("Nothing was done."))
        }
    }

    pub fn answer(&self, prompt: &str) -> Res<String> {
        let mut err = io::stderr().lock();
        let _ = write!(err, "{}", clean(prompt)).and_then(|()| err.flush());
        let mut line = String::new();
        let read = io::stdin().lock().read_line(&mut line);
        if !matches!(read, Ok(1..)) {
            let _ = writeln!(err);
            return Err(Fail::new("Nothing was done."));
        }
        Ok(line.trim().to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_text_cannot_steer_a_terminal() {
        assert_eq!(clean("a\x1b[2Jb\r\u{9b}c\u{202e}\td\n"), "a[2Jbc\td\n");
        assert_eq!(brief("one two three\nfour", 8), "one two…");
        assert_eq!(brief("short\nmore", 8), "short");
    }
}
