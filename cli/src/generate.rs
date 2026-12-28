//! Help, the manual page and shell completions, all from the one table.
use crate::{
    project,
    spec::{COMMANDS, Cmd, EXITS, GLOBAL, Opt, Words},
    wb::{Action, View},
    worker::{self, Fail, Res},
};
use std::fmt::Write;

fn wrap(text: &str, indent: usize, width: usize) -> String {
    let mut out = String::new();
    let mut at = 0;
    for word in text.split_whitespace() {
        let long = word.chars().count();
        if at > 0 && at + 1 + long > width - indent {
            out.push('\n');
            out.push_str(&" ".repeat(indent));
            at = 0;
        } else if at > 0 {
            out.push(' ');
            at += 1;
        }
        out.push_str(word);
        at += long;
    }
    out
}

fn options(out: &mut String, all: impl Iterator<Item = &'static Opt>) {
    for o in all {
        let _ = writeln!(out, "  {}\n          {}", o.shown(), wrap(o.help, 10, 78));
    }
}

pub fn help(cmd: Option<&'static Cmd>) -> String {
    let mut out = String::new();
    let Some(cmd) = cmd else {
        out.push_str("Formation makes improvements to your projects and tests them before you see them.\n\nUsage: formation COMMAND [OPTIONS]\n\n");
        for c in COMMANDS {
            let _ = writeln!(out, "  {:<11} {}", c.name, c.summary);
        }
        out.push_str("\nOptions for every command\n");
        options(&mut out, GLOBAL.iter());
        out.push_str("\n'formation help COMMAND' and 'man formation' say more.\nWithout a command, formation says what comes next.\n");
        return out;
    };
    let _ = writeln!(out, "{}\n\nUsage: {}", cmd.summary, cmd.usage());
    if !cmd.detail.is_empty() {
        let _ = writeln!(out, "\n{}", wrap(cmd.detail, 0, 78));
    }
    out.push_str("\nOptions\n");
    options(&mut out, cmd.all());
    if !cmd.examples.is_empty() {
        out.push_str("\nExamples\n");
        for e in cmd.examples {
            let _ = writeln!(out, "  {e}");
        }
    }
    out
}

/// Text as roff shows it unchanged.
fn roff(text: &str) -> String {
    let text = text.replace('\\', "\\e").replace('-', "\\-");
    if text.starts_with(['.', '\'']) {
        format!("\\&{text}")
    } else {
        text
    }
}

pub fn manual() -> String {
    let mut out = format!(
        ".TH FORMATION 1 \"\" \"formation {}\" \"User Commands\"\n.SH NAME\nformation \\- improve a project with AI, tested before you see it\n.SH SYNOPSIS\n.B formation\n.I COMMAND\n[\\fIOPTIONS\\fR]\n.SH DESCRIPTION\n",
        env!("CARGO_PKG_VERSION")
    );
    for text in [
        "Formation takes one improvement from a goal to a tested change on a new branch of your own repository. It works in a private copy, runs the checks you allow in a sandbox, and has another model review the change. Your files and current branch stay as they are.",
        "Without a command it says what is missing for a first run, or what is going on. Every command asks before it sends project text to a model, allows a check, changes your repository or removes something.",
    ] {
        let _ = writeln!(out, "{}\n.PP", roff(text));
    }
    out.push_str("Name a RUN by the first characters of its number, at least 4. Without one, a command takes the latest run that fits in the project this folder belongs to.\n.SH COMMANDS\n");
    for c in COMMANDS {
        let _ = writeln!(out, ".SS {}\n{}.", roff(&c.usage()), roff(c.summary));
        if !c.detail.is_empty() {
            let _ = writeln!(out, "{}", roff(c.detail));
        }
        for o in c.options.iter().flat_map(|o| o.iter()) {
            let _ = writeln!(out, ".TP\n.B {}\n{}.", roff(o.shown().trim()), roff(o.help));
        }
        if !c.examples.is_empty() {
            out.push_str(".PP\n.nf\n");
            for e in c.examples {
                let _ = writeln!(out, "    {}", roff(e));
            }
            out.push_str(".fi\n");
        }
    }
    out.push_str(".SH OPTIONS FOR EVERY COMMAND\n");
    for o in GLOBAL {
        let _ = writeln!(out, ".TP\n.B {}\n{}.", roff(o.shown().trim()), roff(o.help));
    }
    out.push_str(".SH EXIT STATUS\n");
    for (code, what) in EXITS {
        let _ = writeln!(out, ".TP\n.B {code}\n{}", roff(what));
    }
    out.push_str(".SH JSON\n");
    out.push_str("With \\-\\-json every line of output is one JSON object with an \"event\". \"stage\" and \"progress\" lines report work. A \"view\" line answers, with a plain sentence in \"say\" and the whole answer in \"view\". \"error\" gives a \"message\". The last line is the result. These are the headless worker's own events, and \"v\" is their version. Nothing is asked, so a command that needs a yes also needs \\-\\-yes.\n");
    out.push_str(".SH ENVIRONMENT\n.TP\n.B NO_COLOR\nLeave out color.\n.TP\n.B XDG_DATA_HOME\nWhere the library is kept. The default is ~/.local/share.\n.SH FILES\n.TP\n.I ~/.local/share/formation\nYour library, private copies and sign\\-ins. Only you can read it.\n");
    out
}

/// Projects, runs and computers for a completion. Reads only, and only what exists.
pub fn words(kind: &str) -> String {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(std::path::PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            std::env::var_os("HOME").map(|h| std::path::Path::new(&h).join(".local/share"))
        });
    if !base.is_some_and(|b| b.join("formation/workbench.sqlite3").exists()) {
        return String::new();
    }
    let mut out = String::new();
    // A name with a space would be two words, so its number stands in.
    let word = |name: &str, number: i64| {
        let one = |c: char| c.is_alphanumeric() || "._-".contains(c);
        if name.chars().all(one) {
            name.to_owned()
        } else {
            number.to_string()
        }
    };
    if kind == "computers" {
        for m in crate::computers::all().unwrap_or_default() {
            let _ = writeln!(out, "{}", word(&m.reach.name, m.id));
        }
        return out;
    }
    let Ok((_, projects, _)) = project::linked() else {
        return out;
    };
    for p in projects {
        if kind == "projects" {
            let _ = writeln!(out, "{}", word(&p.name, p.project));
        } else if let Ok((_, View::Runs { runs, .. })) =
            worker::ask(Action::Runs { project: p.project })
        {
            for r in runs.iter().take(20) {
                let _ = writeln!(out, "{}", crate::runs::short(&r.id));
            }
        }
    }
    out
}

pub fn completion(shell: &str) -> Res<String> {
    match shell {
        "bash" => Ok(bash()),
        "zsh" => Ok(zsh()),
        "fish" => Ok(fish()),
        _ => Err(Fail::usage("Name bash, zsh or fish.")),
    }
}

fn names() -> String {
    let all: Vec<_> = COMMANDS.iter().map(|c| c.name).collect();
    all.join(" ")
}

/// The words of one command that is not described by its table alone.
fn plain(cmd: &Cmd) -> Words {
    if cmd.name == "help" {
        Words::Nothing
    } else {
        cmd.words
    }
}

fn bash() -> String {
    let offer = |w: Words| match w {
        Words::Nothing => ":".into(),
        Words::Files => "compopt -o default; COMPREPLY=()".into(),
        Words::Folders => {
            "compopt -o filenames; mapfile -t COMPREPLY < <(compgen -d -- \"$cur\")".into()
        }
        Words::Projects => "_formation_offer \"$(formation --words projects 2>/dev/null)\"".into(),
        Words::Runs => "_formation_offer \"$(formation --words runs 2>/dev/null)\"".into(),
        Words::Computers => {
            "_formation_offer \"$(formation --words computers 2>/dev/null)\"".into()
        }
        Words::These(all) => format!("_formation_offer \"{}\"", all.join(" ")),
    };
    let mut values = String::new();
    let mut opts = String::new();
    let mut words = String::new();
    for c in COMMANDS {
        let all: Vec<_> = c.all().collect();
        let long: Vec<_> = all.iter().map(|o| format!("--{}", o.long)).collect();
        let _ = writeln!(
            opts,
            "    {}) _formation_offer \"{}\" ;;",
            c.name,
            long.join(" ")
        );
        for o in all.iter().filter(|o| !o.value.is_empty()) {
            let short = o
                .short
                .map_or(String::new(), |s| format!("|{}:-{s}", c.name));
            let _ = writeln!(
                values,
                "    {}:--{}{short}) {}; return ;;",
                c.name,
                o.long,
                offer(o.words)
            );
        }
        let what = if c.name == "help" {
            format!("_formation_offer \"{}\"", names())
        } else {
            offer(plain(c))
        };
        let _ = writeln!(words, "    {}) {what} ;;", c.name);
    }
    format!(
        "# bash completion for formation. Made by 'formation completion bash'.
_formation_offer() {{ mapfile -t COMPREPLY < <(compgen -W \"$1\" -- \"$cur\"); }}
_formation() {{
  local cur=${{COMP_WORDS[COMP_CWORD]}} prev=${{COMP_WORDS[COMP_CWORD-1]}} cmd= i
  COMPREPLY=()
  for ((i = 1; i < COMP_CWORD; i++)); do
    [[ ${{COMP_WORDS[i]}} == -* ]] || {{ cmd=${{COMP_WORDS[i]}}; break; }}
  done
  if [[ -z $cmd ]]; then
    _formation_offer \"{} --json --yes --help --version\"
    return
  fi
  case $cmd:$prev in
{values}  esac
  if [[ $cur == -* ]]; then
    case $cmd in
{opts}    esac
    return
  fi
  case $cmd in
{words}  esac
}}
complete -F _formation formation
",
        names()
    )
}

/// Text inside single quotes of a shell.
fn quoted(text: &str) -> String {
    text.replace('\'', "'\\''")
}

fn zsh() -> String {
    let offer = |w: Words| match w {
        Words::Nothing => " ".into(),
        Words::Files => "_files".into(),
        Words::Folders => "_files -/".into(),
        Words::Projects => "_formation_words projects".into(),
        Words::Runs => "_formation_words runs".into(),
        Words::Computers => "_formation_words computers".into(),
        Words::These(all) => format!("({})", all.join(" ")),
    };
    // Brackets and colons end a description inside _arguments.
    let told = |text: &str| {
        quoted(text)
            .replace('[', "(")
            .replace(']', ")")
            .replace(':', "\\:")
    };
    let mut list = String::new();
    let mut cases = String::new();
    for c in COMMANDS {
        let _ = writeln!(list, "    '{}:{}'", c.name, quoted(c.summary));
        let _ = write!(cases, "    {}) _arguments -s", c.name);
        for o in c.all() {
            let take = if o.value.is_empty() {
                String::new()
            } else {
                format!(":{}:{}", told(o.value), offer(o.words))
            };
            let _ = write!(cases, " \\\n      '*--{}[{}]{take}'", o.long, told(o.help));
            if let Some(s) = o.short {
                let _ = write!(cases, " \\\n      '*-{s}[{}]{take}'", told(o.help));
            }
        }
        let what = if c.name == "help" {
            format!("({})", names())
        } else {
            offer(plain(c))
        };
        let _ = writeln!(
            cases,
            " \\\n      '*:{}:{what}' ;;",
            told(if c.args.is_empty() { "word" } else { c.args })
        );
    }
    format!(
        "#compdef formation
# zsh completion for formation. Made by 'formation completion zsh'.
_formation_words() {{
  local -a found
  found=(${{(f)\"$(formation --words $1 2>/dev/null)\"}})
  compadd -a found
}}
_formation() {{
  local -a commands
  commands=(
{list}  )
  local at=2
  while (( at < CURRENT )) && [[ $words[at] == -* ]]; do (( at++ )); done
  if (( at >= CURRENT )); then
    _describe command commands
    return
  fi
  local cmd=$words[at]
  words=($words[at,-1])
  (( CURRENT -= at - 1 ))
  case $cmd in
{cases}  esac
}}
if [[ $funcstack[1] == _formation ]]; then _formation \"$@\"; else compdef _formation formation; fi
"
    )
}

fn fish() -> String {
    let mut out = String::from(
        "# fish completion for formation. Made by 'formation completion fish'.\ncomplete -c formation -f\n",
    );
    for c in COMMANDS {
        let _ = writeln!(
            out,
            "complete -c formation -n __fish_use_subcommand -a {} -d '{}'",
            c.name,
            quoted(c.summary)
        );
    }
    let offer = |w: Words| match w {
        Words::Nothing => String::new(),
        Words::Files => " -F".into(),
        Words::Folders => " -a '(__fish_complete_directories)'".into(),
        Words::Projects => " -a '(formation --words projects 2>/dev/null)'".into(),
        Words::Runs => " -a '(formation --words runs 2>/dev/null)'".into(),
        Words::Computers => " -a '(formation --words computers 2>/dev/null)'".into(),
        Words::These(all) => format!(" -a '{}'", all.join(" ")),
    };
    for c in COMMANDS {
        let on = format!(
            "complete -c formation -n '__fish_seen_subcommand_from {}'",
            c.name
        );
        for o in c.all() {
            let short = o.short.map_or(String::new(), |s| format!(" -s {s}"));
            let take = if o.value.is_empty() {
                String::new()
            } else {
                format!(" -r{}", offer(o.words))
            };
            let _ = writeln!(
                out,
                "{on} -l {}{short}{take} -d '{}'",
                o.long,
                quoted(o.help)
            );
        }
        let what = if c.name == "help" {
            format!(" -a '{}'", names())
        } else {
            offer(plain(c))
        };
        if !what.is_empty() {
            let _ = writeln!(out, "{on}{what}");
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spec::find;

    #[test]
    fn help_and_manual_name_every_command_and_option() {
        let manual = manual();
        for c in COMMANDS {
            assert!(help(None).contains(c.name));
            let own = help(find(c.name));
            assert!(own.lines().all(|l| l.chars().count() <= 100), "{own}");
            for o in c.all() {
                assert!(own.contains(&format!("--{}", o.long)));
                assert!(manual.contains(&roff(&format!("--{}", o.long))));
            }
        }
        // A line that begins with a dot is a request to roff, not text.
        for line in manual.lines().filter(|l| l.starts_with('.')) {
            let name = line.split_whitespace().next().unwrap_or_default();
            assert!(
                [".TH", ".SH", ".SS", ".B", ".I", ".TP", ".PP", ".nf", ".fi"].contains(&name),
                "{line}"
            );
        }
    }
}
