//! Propose a check that looks at a project's pages.
//!
//! The build files in the linked commit say how the project serves its pages.
//! Nothing is run, saved or downloaded. The owner reads the command, the
//! pages and the sizes, and allows them or not.
use super::super::{runner, suggest};
use crate::{Result, bench::*};
use rusqlite::Connection;
use serde_json::Value;

/// The name of the proposed check.
const NAME: &str = "pages";
const PORT: u16 = 4173;
/// Browsers that speak the protocol, under the names they are installed by.
const BROWSERS: &[&str] = &[
    "chromium",
    "chromium-browser",
    "google-chrome-stable",
    "google-chrome",
    "microsoft-edge-stable",
    "brave",
    "brave-browser",
];
/// Scripts of a `package.json` that serve pages, best first.
const SCRIPTS: &[&str] = &["dev", "start", "preview", "serve"];
/// Servers that take the port as this argument.
const TAKES_PORT: &[&str] = &[
    "vite",
    "next",
    "astro",
    "nuxt",
    "webpack",
    "ng ",
    "http-server",
];
/// Folders that can hold pages without a build, best first.
const PLACES: &[&str] = &["", "public", "site", "www", "docs", "src"];
/// The most pages proposed.
const PAGES: usize = 4;

/// How a project serves its pages.
#[derive(Debug, PartialEq)]
struct Serving {
    command: String,
    folder: String,
    pages: Vec<Page>,
    /// It needs packages from outside the repository.
    packages: bool,
}

fn page(name: &str, path: &str) -> Page {
    Page {
        name: name.into(),
        path: path.into(),
        steps: vec![],
        still: false,
    }
}

/// The port a command names itself.
fn port_in(command: &str) -> Option<u16> {
    for word in command.split(|c: char| c.is_whitespace() || matches!(c, '=' | ':')) {
        let number = word.parse::<u16>().ok().filter(|n| *n >= 1024);
        if number.is_some() {
            return number;
        }
    }
    None
}

/// `tops` are the folders of the project's repositories in a private copy. A
/// single repository is the whole copy, so its folder has no name.
fn serving(
    tops: &[String],
    files: &[&str],
    read: &dyn Fn(&str) -> Option<String>,
    port: u16,
) -> Option<Serving> {
    let deep = tops
        .iter()
        .map(|t| suggest::under(t, "x").matches('/').count())
        .max()
        .unwrap_or_default();
    let mut manifests: Vec<&str> = files
        .iter()
        .copied()
        .filter(|f| {
            f.rsplit('/').next() == Some("package.json") && f.matches('/').count() <= 2 + deep
        })
        .collect();
    manifests.sort_by_key(|f| (f.matches('/').count(), *f));
    for at in manifests {
        let Some(manifest) = read(at).and_then(|t| serde_json::from_str::<Value>(&t).ok()) else {
            continue;
        };
        let script = SCRIPTS.iter().find_map(|name| {
            let text = manifest["scripts"][name].as_str()?;
            Some((*name, text.to_owned()))
        });
        let Some((name, text)) = script else { continue };
        let filled = |key: &str| manifest[key].as_object().is_some_and(|o| !o.is_empty());
        let takes = TAKES_PORT.iter().any(|t| text.contains(t));
        return Some(Serving {
            command: if takes {
                format!("npm run {name} -- --port {port}")
            } else {
                format!("npm run {name}")
            },
            folder: at
                .strip_suffix("package.json")
                .unwrap_or_default()
                .trim_end_matches('/')
                .into(),
            pages: vec![page("home", "/")],
            packages: filled("dependencies") || filled("devDependencies"),
        });
    }
    let places = tops.iter().flat_map(|top| {
        PLACES.iter().map(move |place| match *place {
            "" => top.clone(),
            place => suggest::under(top, place),
        })
    });
    for place in places {
        if !files.contains(&suggest::under(&place, "index.html").as_str()) {
            continue;
        }
        let mut pages = vec![page("home", "/")];
        for file in files {
            let rest = if place.is_empty() {
                Some(*file)
            } else {
                file.strip_prefix(&*place).and_then(|f| f.strip_prefix('/'))
            };
            let stem = rest.and_then(|f| f.strip_suffix(".html"));
            if let Some(stem) = stem.filter(|s| *s != "index" && *s != "home")
                && valid_check_name(stem)
                && pages.len() < PAGES
            {
                pages.push(page(stem, &format!("/{stem}.html")));
            }
        }
        return Some(Serving {
            command: format!(
                "python3 -m http.server {port} --bind 127.0.0.1{}",
                if place.is_empty() {
                    String::new()
                } else {
                    format!(" --directory {place}")
                }
            ),
            folder: String::new(),
            pages,
            packages: false,
        });
    }
    None
}

pub(in super::super) fn propose(
    db: &Connection,
    project: i64,
    command: &str,
    port: Option<u16>,
    pages: Vec<Page>,
    sizes: Vec<Size>,
) -> Result<View> {
    let command = command.trim();
    if command.len() > 1024 || command.chars().any(char::is_control) {
        return Err("Give the command on one line of at most 1024 characters.".into());
    }
    let ground = suggest::Ground::open(db, project)?;
    let files = ground.files();
    let tops: Vec<String> = ground.parts.iter().map(|(top, _)| top.clone()).collect();
    let granted = runner::saved(db, project)?.map(|s| s.runner);
    let nothing = |note: String| View::Suggested {
        project,
        kinds: vec![],
        notes: vec![note],
        prepare: false,
        runner: None,
        fetch: vec![],
    };
    let port = port.or_else(|| port_in(command)).unwrap_or(PORT);
    let found = if command.is_empty() {
        serving(
            &tops,
            &files,
            &|path| suggest::blob(&ground, &files, path),
            port,
        )
    } else {
        Some(Serving {
            command: command.into(),
            folder: String::new(),
            pages: vec![page("home", "/")],
            packages: false,
        })
    };
    let Some(found) = found else {
        return Ok(nothing("Formation found no pages in this project. Give the command that starts its server, and the port it listens on.".into()));
    };
    if found.packages && granted.as_ref().is_none_or(|g| g.modules.is_empty()) {
        return Ok(nothing("The project's server needs its Node.js packages. Allow the project's other checks first, because those bring the packages along. Then ask for this again.".into()));
    }
    let mut search = runner::search();
    if let Some(granted) = &granted {
        // The versions its other checks use come first.
        search.splice(0..0, granted.path.iter().map(Into::into));
    }
    let Some(browser) = BROWSERS
        .iter()
        .find(|b| runner::locate(&search, b).is_some())
    else {
        return Ok(nothing("Formation found no browser that a check can use. Install Chromium from your distribution or with Nix, and start Formation again. Your own browser and its profile are never used.".into()));
    };
    let mut programs: Vec<String> = ["sh", "env", browser].map(String::from).to_vec();
    programs.extend(suggest::words(&search, &found.command));
    if found.command.starts_with("npm ") {
        programs.extend(["node", "npm"].map(String::from));
    }
    if found.command.starts_with("python3 ") {
        programs.push("python3".into());
    }
    programs.sort();
    programs.dedup();
    let View::Toolchain {
        roots,
        path,
        missing,
    } = runner::toolchain_in(&search, &programs, &[])?
    else {
        return Err("The programs could not be found.".into());
    };
    if !missing.is_empty() {
        return Ok(nothing(format!(
            "The check of pages needs {}, which Formation did not find on this computer.",
            missing.join(", ")
        )));
    }
    let check = Check {
        name: NAME.into(),
        argv: vec!["sh".into(), "-c".into(), found.command],
        folder: found.folder,
        cache: Cache::Fresh,
        limits: suggest::limits(600),
        look: Some(Box::new(Look {
            browser: (*browser).into(),
            port,
            pages: if pages.is_empty() { found.pages } else { pages },
            sizes: if sizes.is_empty() {
                vec![
                    Size {
                        width: 1280,
                        height: 800,
                    },
                    Size {
                        width: 390,
                        height: 844,
                    },
                ]
            } else {
                sizes
            },
        })),
    };
    let mut runner = granted.unwrap_or(Runner {
        schema: RUNNER_SCHEMA.into(),
        roots: vec![],
        path: vec![],
        env: Default::default(),
        files: Default::default(),
        modules: String::new(),
        checks: vec![],
    });
    runner.roots.extend(roots);
    runner.roots.sort_unstable();
    runner.roots.dedup();
    for at in path {
        if !runner.path.contains(&at) {
            runner.path.push(at);
        }
    }
    runner.checks.retain(|c| c.name != NAME);
    runner.checks.push(check);
    validate_runner(&runner)?;
    Ok(View::Suggested {
        project,
        kinds: vec!["pages".into()],
        notes: vec!["The pages open in a browser inside the sandbox, with an empty profile and no network. What the project's server loads from the internet is missing from the pictures.".into()],
        prepare: false,
        runner: Some(Box::new(runner)),
        fetch: vec![],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_files_say_how_pages_are_served() {
        let vite = r#"{"scripts":{"dev":"vite","test":"vitest"},"devDependencies":{"vite":"7"}}"#;
        let one = [String::new()];
        let got = serving(
            &one,
            &["web/package.json", "web/index.html"],
            &|_| Some(vite.into()),
            4173,
        );
        let got = got.unwrap();
        assert_eq!(got.command, "npm run dev -- --port 4173");
        assert!(got.folder == "web" && got.packages);
        let plain = r#"{"scripts":{"start":"node server.js"}}"#;
        let got = serving(&one, &["package.json"], &|_| Some(plain.into()), 4173).unwrap();
        assert!(got.command == "npm run start" && !got.packages && got.folder.is_empty());
        // No script serves pages, so the plain files do.
        let got = serving(
            &one,
            &[
                "package.json",
                "docs/index.html",
                "docs/about.html",
                "docs/A b.html",
            ],
            &|_| Some("{}".into()),
            5000,
        )
        .unwrap();
        assert!(
            got.command
                .ends_with("5000 --bind 127.0.0.1 --directory docs")
        );
        let names: Vec<&str> = got.pages.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["home", "about"]);
        assert_eq!(serving(&one, &["src/main.rs"], &|_| None, 1), None);
        // With several repositories, each has a folder of its own.
        let both = ["api".to_owned(), "web".to_owned()];
        let files = ["api/main.py", "web/public/index.html", "web/public/a.html"];
        let got = serving(&both, &files, &|_| None, 5000).unwrap();
        assert!(got.command.ends_with("--directory web/public"));
        assert_eq!(got.pages[1].path, "/a.html");
    }

    #[test]
    fn a_command_can_name_its_port() {
        assert_eq!(port_in("npm run dev -- --port 8080"), Some(8080));
        assert_eq!(port_in("python3 -m http.server 9000"), Some(9000));
        assert_eq!(port_in("serve --listen=127.0.0.1:3001"), Some(3001));
        assert_eq!(port_in("make serve"), None);
    }
}
