//! A verified change as a pull request on GitHub, when its owner asks for one.
//!
//! The owner's own GitHub command line does the talking, under the account it
//! is signed in to. Formation never sees that sign-in. The linked repository's
//! configuration and hooks stay out: only its remote's address is read, and the
//! push starts from an empty repository that borrows its objects.
//!
//! Every step looks first and then acts, so one whose answer was lost can be
//! asked for again without a second pull request.
use super::{
    cycle::{self, Run},
    gitbox::{self, Call},
    repos,
};
use crate::{Result, bench::*, snapshot::hash};
use rusqlite::Connection;
use serde_json::Value;
use std::{
    env, fs,
    os::unix::{
        ffi::OsStrExt,
        fs::{DirBuilderExt, MetadataExt},
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

const MISSING: &str = "Work with GitHub needs its own command line, gh, and Git on this computer. Install them, then sign in with gh auth login.";
pub(super) const SILENT: &str = "GitHub did not answer. Check the network, and that gh auth status shows you signed in to github.com. Nothing was sent.";
const REFUSED: &str =
    "GitHub refused the account that gh is signed in to. Look at gh auth status. Nothing was sent.";
const ELSEWHERE: &str = "Formation works with github.com only, and this project has no remote there. Put a change on a branch and push it yourself.";
const TITLE: usize = 72;

/// The owner's own programs, and the environment they get.
pub(super) struct Hub {
    gh: PathBuf,
    git: PathBuf,
    path: std::ffi::OsString,
}

fn found(path: &std::ffi::OsStr, name: &str) -> Option<PathBuf> {
    env::split_paths(path)
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(name))
        .find(|p| fs::metadata(p).is_ok_and(|m| m.is_file() && m.mode() & 0o111 != 0))
}

impl Hub {
    pub(super) fn new() -> Result<Self> {
        let path = env::var_os("PATH").ok_or(MISSING)?;
        let path = env::join_paths(env::split_paths(&path).filter(|p| p.is_absolute()))?;
        Ok(Self {
            gh: found(&path, "gh").ok_or(MISSING)?,
            git: found(&path, "git").ok_or(MISSING)?,
            path,
        })
    }

    fn command(&self, program: &Path) -> Command {
        let mut cmd = Command::new(program);
        cmd.env_clear()
            .env("PATH", &self.path)
            .env("LANG", "C.UTF-8")
            .env("NO_COLOR", "1")
            .env("GH_HOST", "github.com")
            .env("GH_PROMPT_DISABLED", "1")
            .env("GH_NO_UPDATE_NOTIFIER", "1")
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .envs(
                ["HOME", "XDG_CONFIG_HOME", "XDG_DATA_HOME"]
                    .into_iter()
                    .filter_map(|k| env::var_os(k).map(|v| (k, v))),
            )
            .current_dir("/")
            .process_group(0)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        // gh can keep its sign-in in the desktop's keyring.
        // SAFETY: getuid cannot fail and touches no memory.
        let room = PathBuf::from(format!("/run/user/{}", unsafe { libc::getuid() }));
        if room.join("bus").exists() {
            cmd.env("XDG_RUNTIME_DIR", &room).env(
                "DBUS_SESSION_BUS_ADDRESS",
                format!("unix:path={}/bus", room.display()),
            );
        }
        cmd
    }

    /// What GitHub holds at one address. None when it says there is nothing.
    pub(super) fn read(&self, address: &str) -> Result<Option<Value>> {
        let child = self
            .command(&self.gh)
            .args(["api", "--method", "GET", address])
            .spawn()
            .map_err(|_| MISSING)?;
        let (ok, bytes) = gitbox::collect(child, 8 << 20, 30).map_err(|_| SILENT)?;
        let value: Value = serde_json::from_slice(&bytes).map_err(|_| SILENT)?;
        match (ok, value["status"].as_str()) {
            (true, _) => Ok(Some(value)),
            (false, Some("404")) => Ok(None),
            (false, Some("401" | "403")) => Err(REFUSED.into()),
            _ => Err(SILENT.into()),
        }
    }

    /// The answer to a question in GitHub's query language. It is only ever
    /// asked to read.
    pub(super) fn graph(&self, query: &str, with: &[String]) -> Result<Value> {
        let mut cmd = self.command(&self.gh);
        cmd.args(["api", "graphql", "-f", &format!("query={query}")]);
        for value in with {
            cmd.args(["-f", value]);
        }
        let child = cmd.spawn().map_err(|_| MISSING)?;
        let (ok, bytes) = gitbox::collect(child, 8 << 20, 30).map_err(|_| SILENT)?;
        let mut value: Value = serde_json::from_slice(&bytes).map_err(|_| SILENT)?;
        match value["status"].as_str() {
            Some("401" | "403") => Err(REFUSED.into()),
            // What is not there or not shown is null beside an error.
            _ if value["data"].is_object() && (ok || value["errors"][0]["type"] == "NOT_FOUND") => {
                Ok(value["data"].take())
            }
            _ => Err(SILENT.into()),
        }
    }

    /// What one job of GitHub's own runners wrote, while GitHub keeps it.
    pub(super) fn log(&self, repository: &str, job: u64) -> Option<String> {
        let child = self
            .command(&self.gh)
            .args(["api", "--method", "GET"])
            .arg(format!("repos/{repository}/actions/jobs/{job}/logs"))
            .spawn()
            .ok()?;
        let (ok, bytes) = gitbox::collect(child, 32 << 20, 60).ok()?;
        ok.then(|| String::from_utf8_lossy(&bytes).into_owned())
    }

    fn pulls(&self, repository: &str, args: &[&str]) -> Result<(bool, Vec<u8>)> {
        let child = self
            .command(&self.gh)
            .arg("pr")
            .args(args)
            .args(["--repo", repository])
            .spawn()
            .map_err(|_| MISSING)?;
        gitbox::collect(child, 8 << 20, 60)
    }

    /// Pull requests from one branch of the repository itself, newest first.
    fn from(&self, repository: &str, branch: &str) -> Result<Vec<Value>> {
        let (ok, bytes) = self.pulls(
            repository,
            &[
                "list",
                "--head",
                branch,
                "--state",
                "all",
                "--json",
                "number,url,state,baseRefName,headRefOid,isCrossRepository",
            ],
        )?;
        let all: Vec<Value> = if ok {
            serde_json::from_slice(&bytes)?
        } else {
            return Err(SILENT.into());
        };
        Ok(all
            .into_iter()
            .filter(|p| p["isCrossRepository"] == false)
            .collect())
    }

    /// The commit a branch on GitHub points at.
    pub(super) fn tip(&self, repository: &str, branch: &str) -> Result<Option<String>> {
        let found = self.read(&format!("repos/{repository}/git/ref/heads/{branch}"))?;
        Ok(found.and_then(|v| v["object"]["sha"].as_str().map(str::to_owned)))
    }

    /// Send one commit to one branch. A new branch must not exist there, and
    /// an existing one only moves forward.
    fn push(&self, room: &Path, objects: &Path, offer: &PullOffer) -> Result<()> {
        const UNTAKEN: &str = "GitHub did not take the branch. Its rules may forbid it, or the account may not push there. No pull request was opened.";
        let odd = objects
            .as_os_str()
            .as_bytes()
            .iter()
            .any(|b| b.is_ascii_control());
        if odd {
            return Err(
                "The linked repository's folder name holds characters Git cannot use here.".into(),
            );
        }
        let start = self
            .command(&self.git)
            .args(["-c", "init.templateDir=", "init", "-q", "--bare"])
            .arg(room)
            .spawn()?;
        if !gitbox::collect(start, 4096, 20)?.0 {
            return Err("Git could not prepare the branch. Nothing was sent.".into());
        }
        let mut line = objects.as_os_str().as_bytes().to_vec();
        line.push(b'\n');
        fs::create_dir_all(room.join("objects/info"))?;
        fs::write(room.join("objects/info/alternates"), line)?;
        // gh hands its sign-in to Git by itself. Formation never reads it.
        let gh = self.gh.to_str().ok_or(MISSING)?.replace('\'', "'\\''");
        let helper = format!("credential.helper=!'{gh}' auth git-credential");
        let target = format!("{}:refs/heads/{}", offer.commit, offer.branch);
        let lease = format!("--force-with-lease=refs/heads/{}:", offer.branch);
        let mut cmd = self.command(&self.git);
        cmd.arg("--git-dir").arg(room).args([
            "-c",
            "credential.helper=",
            "-c",
            &helper,
            "-c",
            "protocol.allow=never",
            "-c",
            "protocol.https.allow=always",
            "-c",
            "core.hooksPath=/dev/null",
            "push",
            "--quiet",
            "--no-verify",
        ]);
        if offer.updates.is_none() {
            cmd.arg(&lease);
        }
        cmd.arg(format!("https://github.com/{}.git", offer.repository))
            .arg(&target);
        let sent = gitbox::collect(cmd.spawn()?, 64 * 1024, 300);
        // Whatever Git said, GitHub knows what it holds.
        match self.tip(&offer.repository, &offer.branch) {
            Ok(Some(at)) if at == offer.commit => Ok(()),
            Ok(_) => Err(UNTAKEN.into()),
            Err(_) if sent.is_ok_and(|(ok, _)| ok) => Ok(()),
            Err(_) => Err("The connection was lost, and it is not known whether GitHub has the branch. Ask again. Formation looks before it sends anything.".into()),
        }
    }
}

/// An empty folder that goes away again.
struct Room(PathBuf);
impl Room {
    fn new() -> Result<Self> {
        let name = format!("formation-push-{}-{}", std::process::id(), super::now());
        let path = env::temp_dir().join(name);
        fs::DirBuilder::new().mode(0o700).create(&path)?;
        Ok(Self(path))
    }
}
impl Drop for Room {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The owner and name of a repository on github.com, from a remote's address.
fn slug(address: &str) -> Option<String> {
    let address = address.trim();
    let rest = [
        "https://github.com/",
        "ssh://git@github.com/",
        "git@github.com:",
    ]
    .iter()
    .find_map(|p| address.strip_prefix(p))?;
    let rest = rest.strip_suffix('/').unwrap_or(rest);
    let rest = rest.strip_suffix(".git").unwrap_or(rest);
    valid_repository(rest).then(|| rest.to_owned())
}

/// Where the linked repository's own remote is. Its configuration is read as
/// text and nothing in it is followed.
pub(super) fn remote(root: &Path) -> Result<String> {
    let text = fs::read(root.join(".git/config")).map_err(|_| ELSEWHERE)?;
    let (ok, bytes) = Call::new(&["config", "--file", "-", "--get-all", "remote.origin.url"])
        .input(&text)
        .status()?;
    let text = String::from_utf8_lossy(&bytes);
    ok.then(|| text.lines().next().and_then(slug))
        .flatten()
        .ok_or(ELSEWHERE.into())
}

/// Text that names nobody and closes nothing. Parts of it were written by a
/// model, and GitHub acts on names and issue numbers.
fn inert(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        match c {
            '@' | '#' => {
                out.push(c);
                out.push('\u{200b}');
            }
            '<' => out.push_str("&lt;"),
            c if c.is_control() && c != '\n' => {}
            c => out.push(c),
        }
    }
    // An issue's full address works like its number.
    out.replace("://", ":\u{200b}//")
}

fn title(goal: &str) -> String {
    let line = goal.lines().next().unwrap_or_default().trim();
    let line = line.strip_suffix('.').unwrap_or(line);
    let short = if line.chars().count() <= TITLE {
        line.to_owned()
    } else {
        let cut: String = line.chars().take(TITLE).collect();
        let whole = cut.rsplit_once(' ').map_or(cut.as_str(), |(a, _)| a);
        format!("{whole}…")
    };
    inert(&short)
}

fn body(run: &Run, view: &RunView) -> String {
    let goals = view.revises.iter().flat_map(|r| &r.goals);
    let mut asked: Vec<&str> = goals.map(String::as_str).collect();
    if !asked.contains(&run.goal.as_str()) {
        asked.push(&run.goal);
    }
    let mut out = format!("## Goal\n\n{}\n", inert(&asked.join("\n\nThen: ")));
    let done: Vec<_> = view.parts.iter().filter(|p| p.done).collect();
    if !done.is_empty() {
        out.push_str("\n## Done in parts\n\n");
        for part in done {
            out.push_str(&format!("* {}\n", inert(&part.goal).replace('\n', " ")));
        }
    }
    if !run.memo.summary.is_empty() {
        out.push_str(&format!("\n## Change\n\n{}\n", inert(&run.memo.summary)));
    }
    out.push_str("\n## Checks\n\n");
    for row in &view.table {
        out.push_str(&format!("* `{}` passed\n", row.check.replace('`', "")));
    }
    let opinion = run.memo.opinions.iter().rev();
    let reviewer = opinion
        .filter(|o| o.attempt == run.attempt)
        .find(|o| o.verdict == Verdict::Accept)
        .map_or("nobody", |o| &o.by);
    out.push_str(&format!(
        "\nWritten by {}. Reviewed by {}.{} The checks ran on the commit that the change was made on. Passing checks do not mean that it is right.\n",
        inert(&run.memo.author),
        inert(reviewer),
        if run.script.is_some() {
            " Their replies are simulated."
        } else {
            ""
        }
    ));
    if !view.altered.is_empty() {
        out.push_str(&format!(
            "\nIt rewrites tests that were there before: {}.\n",
            inert(&view.altered.join(", "))
        ));
    }
    out.push_str("\nMade with Formation.\n");
    out
}

/// GitHub closes the issue a change came from once it is merged. This is the
/// one number that Formation itself writes, and the owner reads it first.
fn closes(run: &Run, repository: &str) -> String {
    match &run.memo.origin {
        Some(Origin::Issue {
            repository: of,
            number,
        }) if of == repository => format!("\nCloses #{number}.\n"),
        _ => String::new(),
    }
}

/// The latest pull request that this run's earlier results are on.
fn earlier(db: &Connection, run: &Run) -> Option<Pull> {
    let runs = run.memo.revises.iter().flat_map(|r| r.runs.iter().rev());
    runs.filter_map(|id| cycle::load(db, id).ok())
        .find_map(|r| r.memo.pull)
}

/// The one repository a result changes. A pull request belongs to one.
fn only(db: &Connection, run: &Run) -> Result<repos::Share> {
    let mut shares = repos::build(db, &run.space, &cycle::commits(run)?)?;
    if shares.len() > 1 {
        let names = shares.iter().map(|s| s.at.as_str());
        return Err(format!("This change is in {}. Formation opens a pull request for a change in one repository. Put this one on a branch in each, and open the pull requests from there.", whereabouts(names)).into());
    }
    shares.pop().ok_or_else(|| "No change was kept.".into())
}

fn plan(db: &Connection, hub: &Hub, run: &Run, want: &Wanted) -> Result<PullOffer> {
    let view = cycle::view(db, &run.id)?;
    let share = only(db, run)?;
    let repository = remote(&share.root)?;
    let about = hub.read(&format!("repos/{repository}"))?.ok_or(
        "GitHub does not show this project's repository to the account that gh is signed in to.",
    )?;
    if about["archived"] == true {
        return Err("That repository on GitHub is archived, so it takes no changes.".into());
    }
    if about["permissions"]["push"] != true {
        return Err("The account that gh is signed in to may not push to that repository. Formation does not work through a fork yet. Put the change on a branch and push it yourself.".into());
    }
    let commits = &share.commits;
    let commit = commits.last().ok_or("No change was kept.")?.clone();

    // A result that grew from one under review moves that pull request on.
    let mut updates = None;
    if let Some(pull) = run.memo.pull.clone().or_else(|| earlier(db, run))
        && pull.repository == repository
        && commits.contains(&pull.commit)
    {
        let now = hub
            .read(&format!("repos/{repository}/pulls/{}", pull.number))?
            .ok_or(SILENT)?;
        if now["state"] == "open" {
            let at = now["head"]["sha"].as_str().unwrap_or_default();
            if at != pull.commit && at != commit {
                return Err(format!("Pull request {} holds commits that Formation did not put there, so it was left alone. Put this result on a branch and join them yourself.", pull.number).into());
            }
            if at == commit {
                return Err(
                    format!("Pull request {} already holds this result.", pull.number).into(),
                );
            }
            updates = Some(pull);
        }
    }
    let base = match (&updates, want.base.as_str()) {
        (Some(pull), _) => pull.base.clone(),
        (None, "") => about["default_branch"].as_str().ok_or(SILENT)?.to_owned(),
        (None, name) => name.to_owned(),
    };
    if !valid_branch(&base) {
        return Err("Formation cannot use the name of that base branch.".into());
    }
    if updates.is_none() {
        // Nothing of the owner's may travel along unseen.
        let between = hub.read(&format!(
            "repos/{repository}/compare/{}...{}?per_page=1",
            base.replace('/', "%2F"),
            share.base
        ))?;
        match between.as_ref().and_then(|v| v["status"].as_str()) {
            Some("identical" | "behind") => {}
            Some(_) => return Err(format!("This result started from work that is not in {base} on GitHub, and a pull request would carry it along. Push or merge that work first, or name the branch that holds it as the base.").into()),
            None => return Err(format!("GitHub has no branch {base} with the commit this result started from. Push your own commits first, or name another base.").into()),
        }
    }
    let branch = match (&updates, &run.memo.delivered) {
        (Some(pull), _) => pull.branch.clone(),
        (None, Some(there)) => there.branch.clone(),
        (None, None) => branch_for(&run.goal, &run.id),
    };
    if branch == base {
        return Err(
            "The change and its base have the same branch name. Choose another base.".into(),
        );
    }
    if updates.is_none()
        && let Some(at) = hub.tip(&repository, &branch)?
        && at != commit
    {
        return Err(format!("GitHub already has another branch {branch}. Take the local branch back and put the change on one with a new name.").into());
    }
    let mut offer = PullOffer {
        run: run.id.clone(),
        public: about["private"] != true,
        base,
        branch,
        commits: updates.as_ref().map_or(commits.len(), |p| {
            commits.iter().rev().take_while(|c| **c != p.commit).count()
        }),
        commit,
        draft: want.draft && updates.is_none(),
        title: title(&run.goal),
        body: body(run, &view) + &closes(run, &repository),
        updates: updates.map(|p| p.number),
        repository,
        seal: String::new(),
    };
    offer.seal = hash(&serde_json::to_vec(&offer)?);
    Ok(offer)
}

/// What the owner asked for.
pub(super) struct Wanted {
    pub base: String,
    pub draft: bool,
    /// The seal of the offer the owner read. Empty asks for an offer.
    pub seal: String,
    pub confirmed: bool,
}

/// Say what a pull request would hold, or open exactly the one that was read.
pub(super) fn request(
    db: &mut Connection,
    id: &str,
    want: &Wanted,
    emit: &mut cycle::Emit,
) -> Result<View> {
    if want.confirmed == want.seal.is_empty() {
        return Err("Read the pull request first, then confirm the one you read.".into());
    }
    let run = cycle::load(db, id)?;
    let Some(_driver) = cycle::take(&run.space)? else {
        return Err(cycle::BUSY.into());
    };
    let mut run = cycle::load(db, id)?;
    if run.whole.is_some() {
        return Err("This is one part of a larger goal. Use the whole instead.".into());
    }
    if run.state != RunState::Verified {
        return Err("Only a verified change can become a pull request.".into());
    }
    let hub = Hub::new()?;
    let offer = plan(db, &hub, &run, want)?;
    if !want.confirmed {
        return Ok(View::PullOffer {
            offer: Box::new(offer),
        });
    }
    if offer.seal != want.seal {
        return Err(
            "Something changed since you read that pull request. Nothing was sent. Read it again."
                .into(),
        );
    }
    // An update has the earlier result's branch on GitHub and may have another
    // one here.
    let local = match &run.memo.delivered {
        Some(there) => there.branch.clone(),
        None if offer.updates.is_some() => branch_for(&run.goal, &run.id),
        None => offer.branch.clone(),
    };
    cycle::put(db, &mut run, &local, emit)?;
    let room = Room::new()?;
    let objects = only(db, &run)?.root.join(".git/objects");
    hub.push(&room.0, &objects, &offer)?;
    cycle::save(
        db,
        &mut run,
        Some((
            Stage::Prepare,
            "Sent the verified change to a branch on GitHub.",
        )),
        emit,
    )?;
    let number = match offer.updates {
        Some(number) => number,
        None => open(&hub, &offer)?,
    };
    run.memo.pull = Some(Pull {
        url: format!("https://github.com/{}/pull/{number}", offer.repository),
        repository: offer.repository,
        number,
        base: offer.base,
        branch: offer.branch,
        commit: offer.commit,
        at: super::now(),
    });
    let note = if offer.updates.is_some() {
        format!("Moved pull request {number} on to this result.")
    } else {
        format!("Opened pull request {number}. Merging it is up to you.")
    };
    cycle::save(db, &mut run, Some((Stage::Prepare, &note)), emit)?;
    Ok(View::Run {
        run: Box::new(cycle::view(db, id)?),
    })
}

/// Open it, unless an earlier try already did.
fn open(hub: &Hub, offer: &PullOffer) -> Result<u64> {
    let there = || -> Result<Option<u64>> {
        let all = hub.from(&offer.repository, &offer.branch)?;
        Ok(all
            .iter()
            .find(|p| {
                p["state"] == "OPEN"
                    && p["headRefOid"] == offer.commit.as_str()
                    && p["baseRefName"] == offer.base.as_str()
            })
            .and_then(|p| p["number"].as_u64()))
    };
    if let Some(number) = there()? {
        return Ok(number);
    }
    let mut args = vec![
        "create",
        "--head",
        &offer.branch,
        "--base",
        &offer.base,
        "--title",
        &offer.title,
        "--body",
        &offer.body,
    ];
    if offer.draft {
        args.push("--draft");
    }
    // Its answer can be lost on the way, so GitHub is asked what it has.
    let _ = hub.pulls(&offer.repository, &args);
    there()
        .ok()
        .flatten()
        .ok_or("The branch is on GitHub, but no pull request could be confirmed there. Ask again. Formation looks before it opens one.".into())
}

/// What GitHub says about a pull request now. Changes nothing anywhere.
pub(super) fn look(db: &Connection, id: &str) -> Result<View> {
    let run = cycle::load(db, id)?;
    let pull = run
        .memo
        .pull
        .ok_or("This run has no pull request that Formation opened.")?;
    let hub = Hub::new()?;
    let (ok, bytes) = hub
        .pulls(
            &pull.repository,
            &[
                "view",
                &pull.number.to_string(),
                "--json",
                "state,isDraft,mergeable,reviewDecision,headRefOid,statusCheckRollup,reviews,comments",
            ],
        )
        .map_err(|_| SILENT)?;
    if !ok {
        return Err(SILENT.into());
    }
    let now: Value = serde_json::from_slice(&bytes).map_err(|_| SILENT)?;
    let lines = hub
        .read(&format!(
            "repos/{}/pulls/{}/comments?per_page=100&sort=created&direction=desc",
            pull.repository, pull.number
        ))?
        .ok_or(SILENT)?;
    Ok(View::Pull {
        status: Box::new(read(&now, &lines, pull)),
    })
}

fn read(now: &Value, lines: &Value, pull: Pull) -> PullStatus {
    let word = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let checks = list(&now["statusCheckRollup"])
        .iter()
        .take(200)
        .map(|c| {
            // A check run has a conclusion once it is completed. An older
            // commit status has only a state.
            let (name, said) = if c["context"].is_string() {
                (&c["context"], &c["state"])
            } else if c["status"] == "COMPLETED" {
                (&c["name"], &c["conclusion"])
            } else {
                (&c["name"], &Value::Null)
            };
            PullCheck {
                name: clean(&word(name), 200),
                result: match said.as_str() {
                    Some("SUCCESS" | "NEUTRAL" | "SKIPPED") => PullResult::Passed,
                    None | Some("PENDING" | "EXPECTED" | "") => PullResult::Running,
                    Some(_) => PullResult::Failed,
                },
            }
        })
        .collect();
    let said = |r: &Value, by: &Value, at: &Value, inside: &Value| PullRemark {
        by: clean(&word(&by["login"]), 100),
        at: word(at),
        verdict: match r["state"].as_str() {
            Some("APPROVED") => "approved",
            Some("CHANGES_REQUESTED") => "asked for changes",
            _ => "commented",
        }
        .into(),
        place: String::new(),
        text: clean(&word(&r["body"]), 8000),
        inside: matches!(inside.as_str(), Some("OWNER" | "MEMBER" | "COLLABORATOR")),
        fresh: moment(at.as_str().unwrap_or_default()).is_some_and(|at| at >= pull.at),
    };
    let mut remarks: Vec<PullRemark> = vec![];
    for (key, at) in [("reviews", "submittedAt"), ("comments", "createdAt")] {
        for r in list(&now[key]) {
            remarks.push(said(&r, &r["author"], &r[at], &r["authorAssociation"]));
        }
    }
    for r in list(lines) {
        let mut remark = said(&r, &r["user"], &r["created_at"], &r["author_association"]);
        remark.place = clean(&word(&r["path"]), 300);
        if let Some(line) = r["line"].as_u64() {
            remark.place.push_str(&format!(":{line}"));
        }
        remarks.push(remark);
    }
    remarks.retain(|r| !r.text.is_empty() || r.verdict != "commented");
    remarks.sort_by(|a, b| a.at.cmp(&b.at));
    let extra = remarks.len().saturating_sub(50);
    remarks.drain(..extra);
    let mut status = PullStatus {
        note: None,
        state: match (now["state"].as_str(), now["isDraft"] == true) {
            (Some("MERGED"), _) => PullState::Merged,
            (Some("CLOSED"), _) => PullState::Closed,
            (_, true) => PullState::Draft,
            _ => PullState::Open,
        },
        conflicts: now["mergeable"] == "CONFLICTING",
        moved: now["headRefOid"] != pull.commit.as_str(),
        pull,
        checks,
        remarks,
    };
    status.note = note(&status);
    status
}

/// A request for changes made from what was said on a pull request: remarks of
/// people who belong to the repository since the last change, and the names of
/// failed checks.
fn note(status: &PullStatus) -> Option<String> {
    let said = status
        .remarks
        .iter()
        .filter(|r| r.inside && r.fresh && !r.text.is_empty());
    let mut note = String::new();
    for r in said {
        let place = if r.place.is_empty() {
            String::new()
        } else {
            format!(" about {}", r.place)
        };
        note.push_str(&format!("\n* {}{place}: {}", r.by, r.text));
    }
    if !note.is_empty() {
        note.insert_str(0, "Answer these remarks from the review of this change.");
    }
    let failed: Vec<&str> = status
        .checks
        .iter()
        .filter(|c| c.result == PullResult::Failed)
        .map(|c| c.name.as_str())
        .collect();
    if !failed.is_empty() {
        if !note.is_empty() {
            note.push_str("\n\n");
        }
        note.push_str(&format!(
            "These checks failed on GitHub after this change: {}. Find out from the code why, and correct it.",
            failed.join(", ")
        ));
    }
    if note.is_empty() {
        return None;
    }
    Some(shortened(note, MAX_GOAL).0)
}

/// Text that fits, and whether something had to go. What does not fit is left
/// out at a whole character, and the text says so.
pub(super) fn shortened(mut text: String, most: usize) -> (String, bool) {
    const CUT: &str = "\n(Shortened.)";
    if text.len() <= most {
        return (text, false);
    }
    let mut end = most - CUT.len();
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text.truncate(end);
    text.push_str(CUT);
    (text, true)
}

/// Seconds since 1970 of a time as GitHub writes it, such as
/// 2026-12-31T23:59:59Z.
fn moment(text: &str) -> Option<i64> {
    let part = |from: usize, to: usize| text.get(from..to)?.parse::<i64>().ok();
    let (year, month, day) = (part(0, 4)?, part(5, 7)?, part(8, 10)?);
    if !text.ends_with('Z') || !(1..=12).contains(&month) {
        return None;
    }
    // Years that begin in March put the leap day last.
    let (y, m) = if month > 2 {
        (year, month - 3)
    } else {
        (year - 1, month + 9)
    };
    let days = 365 * y + y / 4 - y / 100 + y / 400 + (153 * m + 2) / 5 + day - 1 - 719_468;
    Some(days * 86_400 + part(11, 13)? * 3600 + part(14, 16)? * 60 + part(17, 19)?)
}

/// Words from GitHub are somebody else's. They are shown, never followed.
pub(super) fn clean(text: &str, most: usize) -> String {
    let text: String = text
        .chars()
        .map(|c| if c == '\t' { ' ' } else { c })
        .filter(|c| !hidden(*c) || *c == '\n')
        .take(most)
        .collect();
    text.trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_plain_addresses_on_github_name_a_repository() {
        for good in [
            "https://github.com/some-one/a.project.git\n",
            "https://github.com/some-one/a.project/",
            "git@github.com:some-one/a.project.git",
            "ssh://git@github.com/some-one/a.project",
        ] {
            assert_eq!(slug(good).as_deref(), Some("some-one/a.project"), "{good}");
        }
        for bad in [
            "https://gitlab.com/a/b",
            "https://github.com.example.org/a/b",
            "https://user:secret@github.com/a/b",
            "https://github.com/a",
            "https://github.com/a/b/c",
            "https://github.com/a/..",
            "https://github.com/a/b?c",
            "https://github.com/-a/b",
            "/home/me/project",
            "ext::sh -c touch",
        ] {
            assert_eq!(slug(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_models_words_call_nobody_and_close_nothing() {
        let said = inert("Fixes #12 for @someone, see https://github.com/a/b/issues/3 <img>");
        assert!(!said.contains("#1") && !said.contains("@s"));
        assert!(!said.contains("://") && !said.contains('<'));
    }

    #[test]
    fn a_long_goal_becomes_a_short_title() {
        assert_eq!(
            title("Refuse a negative price.\nMore."),
            "Refuse a negative price"
        );
        let long = title(&"word ".repeat(40));
        assert!(long.chars().count() <= TITLE + 1 && long.ends_with("word…"));
    }

    #[test]
    fn what_github_says_is_read_by_kind() {
        let pull = Pull {
            repository: "a/b".into(),
            number: 7,
            url: String::new(),
            base: "main".into(),
            branch: "x".into(),
            commit: "c".into(),
            at: 1_798_675_200,
        };
        let now = json!({
            "state": "OPEN", "isDraft": false, "mergeable": "CONFLICTING", "headRefOid": "d",
            "statusCheckRollup": [
                {"name": "build", "status": "COMPLETED", "conclusion": "SUCCESS"},
                {"name": "slow", "status": "IN_PROGRESS", "conclusion": ""},
                {"name": "lint", "status": "COMPLETED", "conclusion": "TIMED_OUT"},
                {"context": "old", "state": "PENDING"},
            ],
            "reviews": [{"author": {"login": "b"}, "state": "CHANGES_REQUESTED", "body": "No\u{1b}[2J\u{202e}.", "submittedAt": "2026-12-31T00:00:01Z", "authorAssociation": "OWNER"},
                        {"author": {"login": "b"}, "state": "COMMENTED", "body": "", "submittedAt": "2026-12-31T00:00:02Z"}],
            "comments": [{"author": {"login": "a"}, "body": "Hello", "createdAt": "2026-12-30T00:00:00Z", "authorAssociation": "NONE"}],
        });
        let lines = json!([{"user": {"login": "b"}, "author_association": "MEMBER", "path": "src/a.py",
            "line": 3, "body": "Why?", "created_at": "2026-12-31T00:00:03Z"}]);
        let status = read(&now, &lines, pull);
        let results: Vec<_> = status.checks.iter().map(|c| c.result).collect();
        use PullResult::*;
        assert_eq!(results, [Passed, Running, Failed, Running]);
        assert!(status.conflicts && status.moved && status.state == PullState::Open);
        let said: Vec<_> = status.remarks.iter().map(|r| r.text.as_str()).collect();
        assert_eq!(said, ["Hello", "No[2J.", "Why?"]);
        let sides: Vec<_> = status.remarks.iter().map(|r| (r.inside, r.fresh)).collect();
        assert_eq!(sides, [(false, false), (true, true), (true, true)]);
        assert_eq!(status.remarks[2].place, "src/a.py:3");
        let note = status.note.unwrap();
        assert!(valid_goal(&note) && note.contains("src/a.py:3: Why?") && note.contains("lint"));
        assert!(!note.contains("Hello") && !note.contains("old"));
    }

    #[test]
    fn times_are_read_across_leap_days() {
        assert_eq!(moment("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(moment("2024-02-29T12:00:00Z"), Some(1_709_208_000));
        assert_eq!(moment("2024-03-01T00:00:00Z"), Some(1_709_251_200));
        assert_eq!(moment("2026-12-31T00:00:00Z"), Some(1_798_675_200));
        assert_eq!(moment("yesterday"), None);
    }
}
