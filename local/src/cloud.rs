//! One attended, repository-free Mac trial at a time. This ledger is
//! independent of conversations, model permissions and the scheduler.
mod evidence;
mod grok;
mod kit;

use crate::{Result, Store, environment::*, protocol::nonce};
use grok::{Grok, Provider};
use rusqlite::{Connection, OpenFlags, OptionalExtension, TransactionBehavior, params};
use std::{
    fs::File,
    io::{self, Read},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    time::{SystemTime, UNIX_EPOCH},
};

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

fn open() -> Result<Connection> {
    let path = Store::private_root()?.join("mac-lab.sqlite3");
    let meta = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(&path)?
        .metadata()?;
    if !meta.is_file() || meta.nlink() != 1 || meta.mode() & 0o077 != 0 {
        return Err("The Mac trial ledger must be a private regular file.".into());
    }
    let db = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NOFOLLOW,
    )?;
    db.busy_timeout(std::time::Duration::from_millis(250))?;
    schema(&db)?;
    Ok(db)
}

fn schema(db: &Connection) -> Result<()> {
    db.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA foreign_keys=ON; PRAGMA secure_delete=ON; PRAGMA synchronous=FULL;")?;
    let v: i64 = db.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if v == 0 {
        db.execute_batch("BEGIN IMMEDIATE;
          CREATE TABLE trials(id TEXT PRIMARY KEY, doc TEXT NOT NULL, account TEXT, agent TEXT UNIQUE) STRICT;
          CREATE TABLE events(trial TEXT NOT NULL REFERENCES trials(id) ON DELETE CASCADE,
              revision INTEGER NOT NULL, at INTEGER NOT NULL, kind TEXT NOT NULL, evidence TEXT NOT NULL,
              PRIMARY KEY(trial,revision)) STRICT;
          PRAGMA user_version=1;
          COMMIT;")?;
    } else if v != 1 {
        return Err("Unsupported Mac trial ledger version.".into());
    }
    Ok(())
}

struct Entry {
    run: Run,
    account: Option<String>,
}

fn entries(db: &Connection) -> Result<Vec<Entry>> {
    let mut stmt =
        db.prepare("SELECT id,doc,account,agent FROM trials ORDER BY rowid DESC LIMIT 6")?;
    let mut rows = stmt.query([])?;
    let mut all = vec![];
    while let Some(row) = rows.next()? {
        let run: Run = serde_json::from_str(&row.get::<_, String>(1)?)?;
        if row.get::<_, String>(0)? != run.key.id
            || !kit::valid_hex(&run.key.id, 32)
            || !kit::valid_hex(&run.source, 64)
            || row.get::<_, Option<String>>(3)? != run.agent
            || run.agent.as_deref().is_some_and(|a| !grok::valid_agent(a))
            || (!all.is_empty() && !run.phase.closed())
        {
            return Err("Mac trial data is inconsistent. Reconcile in Grok.".into());
        }
        all.push(Entry {
            run,
            account: row.get(2)?,
        });
    }
    Ok(all)
}

fn view(db: &Connection, copy: Option<String>) -> Result<Desk> {
    let mut runs = entries(db)?.into_iter().map(|row| row.run);
    Ok(Desk {
        v: 1,
        source: kit::fingerprint(),
        files: kit::FILES
            .iter()
            .map(|(name, data)| (name.to_string(), data.len() as u32))
            .collect(),
        current: runs.next(),
        past: runs.collect(),
        copy,
    })
}

fn prepare() -> Result<Entry> {
    let time = now();
    Ok(Entry {
        account: None,
        run: Run {
            key: Key {
                id: nonce()?,
                revision: 0,
            },
            phase: Phase::Prepared,
            source: kit::fingerprint(),
            created: time,
            updated: time,
            agent: None,
            check: None,
            status: None,
            observed_at: None,
            transferred_at: None,
            receipt: None,
            files_match: None,
        },
    })
}

impl Entry {
    fn probe(&mut self, client: &impl Provider, verify: bool) -> bool {
        let r = &mut self.run;
        let mut proof = client.check(&r.key.id);
        if proof.check.state == State::NeedsOwner {
            let at = now();
            if verify && !r.check.as_ref().is_some_and(|last| last.fresh(at)) {
                // The previous reading may expire while the CLI is running.
                proof.check.state = State::Expired;
            } else if proof.account.is_none()
                || self.account.is_some() && self.account != proof.account
                || verify
                    && r.check.as_ref().is_none_or(|last| {
                        last.plan != proof.check.plan
                            || last.reset_at != proof.check.reset_at
                            || last.remaining_percent != proof.check.remaining_percent
                            || last.remaining_basis_points != proof.check.remaining_basis_points
                            || last.extras != proof.check.extras
                    })
            {
                proof.check.state = State::Changed;
            } else if !proof.check.fresh(at) {
                proof.check.state = State::Expired;
            } else {
                self.account = proof.account;
            }
        }
        let ready = proof.check.state == State::NeedsOwner;
        r.check = Some(proof.check);
        ready
    }

    fn observe(&mut self, client: &impl Provider, agent: &str) -> AgentStatus {
        let r = &mut self.run;
        let status = self.account.as_ref().map_or(AgentStatus::Unknown, |id| {
            client.observe(&r.key.id, id, agent)
        });
        r.status = Some(status);
        r.observed_at = Some(now());
        status
    }

    fn approved(&mut self, client: &impl Provider, consent: &Approval) -> Result<bool> {
        if consent.source != self.run.source
            || consent.source != kit::fingerprint()
            || !consent.personal_account
            || !consent.zero_credits
            || !consent.paid_extras_off
            || !consent.fixed_included_model
            || !consent.empty_mac
        {
            return Err("Review all conditions and the exact application first.".into());
        }
        let Some(current) = &mut self.run.check else {
            return Err("Read current usage first.".into());
        };
        if !current.fresh(now()) {
            if current.state == State::NeedsOwner {
                current.state = State::Expired;
            }
            return Ok(false);
        }
        Ok(self.probe(client, true))
    }

    fn change(
        &mut self,
        client: &impl Provider,
        action: Action,
    ) -> Result<(&'static str, Option<String>)> {
        use Phase::*;
        let phase = self.run.phase;
        let linked = self.run.agent.clone();
        let mut copy = None;
        let kind = match action {
            Action::Prepare {} if self.run.key.revision == 0 => "prepared",
            Action::Check {}
                if matches!(phase, Prepared | Linked) && self.run.source == kit::fingerprint() =>
            {
                self.probe(client, false);
                "usage_checked"
            }
            Action::Issue { approval } if phase == Prepared => {
                if self.approved(client, &approval)? {
                    self.run.phase = Issued;
                    copy = Some(brief(&self.run));
                    "brief_released"
                } else {
                    "billing_blocked"
                }
            }
            Action::Link { agent } if phase == Issued && grok::valid_agent(&agent) => {
                match self.observe(client, &agent) {
                    AgentStatus::Active | AgentStatus::Creating => {
                        self.run.agent = Some(agent);
                        self.run.phase = Linked;
                        self.run.check = None;
                        "agent_linked"
                    }
                    _ => "link_blocked",
                }
            }
            Action::Refresh {} if !phase.closed() && linked.is_some() => {
                self.observe(client, linked.as_ref().unwrap());
                "agent_checked"
            }
            Action::Transfer { approval } if phase == Linked => {
                let id = linked.ok_or("Link the Mac agent before transfer.")?;
                if self.observe(client, &id) != AgentStatus::Active {
                    "agent_blocked"
                } else if self.approved(client, &approval)? {
                    self.run.phase = Transferred;
                    self.run.transferred_at = Some(now());
                    copy = Some(kit::terminal(&self.run)?);
                    "terminal_released"
                } else {
                    "billing_blocked"
                }
            }
            Action::Record { receipt }
                if self.run.transferred_at.is_some()
                    && self.run.receipt.is_none()
                    && matches!(phase, Transferred | StopRequested | Stopped) =>
            {
                kit::validate(&self.run, &receipt)?;
                self.run.receipt = Some(receipt);
                "external_receipt"
            }
            Action::MatchFiles { directory }
                if self
                    .run
                    .receipt
                    .as_ref()
                    .is_some_and(|r| r.result == Outcome::Passed) =>
            {
                let matched = evidence::matches(&directory, self.run.receipt.as_ref().unwrap())
                    .unwrap_or(false);
                self.run.files_match = Some(matched);
                "artifact_check"
            }
            Action::StopRequested {} if matches!(phase, Issued | Linked | Transferred) => {
                self.run.phase = StopRequested;
                "owner_requested_stop"
            }
            Action::ConfirmStopped {}
                if matches!(phase, Issued | Linked | Transferred | StopRequested) =>
            {
                self.run.phase = Stopped;
                "owner_observed_stop"
            }
            Action::ConfirmUnused {} if phase == Issued => {
                self.run.phase = Unused;
                "owner_checked_no_agent"
            }
            Action::ConfirmIncluded {} if phase == Stopped => {
                self.run.phase = Reconciled;
                "owner_checked_included_only"
            }
            Action::Cancel {} if phase == Prepared => {
                self.run.phase = Cancelled;
                "local_cancel"
            }
            _ => return Err("Action unavailable in this phase. Reload the Mac trial.".into()),
        };
        self.run.updated = now();
        self.run.key.revision = self
            .run
            .key
            .revision
            .checked_add(1)
            .ok_or("Trial revision limit")?;
        Ok((kind, copy))
    }
}

fn apply(db: &mut Connection, client: &impl Provider, request: Request) -> Result<Desk> {
    if request.v != 1 {
        return Err("Unsupported Mac trial request.".into());
    }
    if matches!(request.action, Action::Read {}) {
        return view(db, None);
    }
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let current = entries(&tx)?.into_iter().next();
    if current.as_ref().map(|e| &e.run.key) != request.key.as_ref() {
        return Err("The Mac trial changed in another window. Reload it.".into());
    }
    let mut entry = if matches!(request.action, Action::Prepare {}) {
        if current.is_some_and(|row| !row.run.phase.closed()) {
            return Err("Finish the open Mac trial first.".into());
        }
        prepare()?
    } else {
        current.ok_or("Prepare the Mac trial first.")?
    };
    let mut copy = None;
    if matches!(request.action, Action::Delete {}) && entry.run.phase.closed() {
        tx.execute("DELETE FROM trials WHERE id=?1", [&entry.run.key.id])?;
    } else {
        if let Action::Link { agent } = &request.action
            && tx
                .query_row("SELECT 1 FROM trials WHERE agent=?1", [agent], |r| {
                    r.get::<_, i64>(0)
                })
                .optional()?
                .is_some()
        {
            return Err("Use a new Grok agent for each Mac trial.".into());
        }
        let kind;
        (kind, copy) = entry.change(client, request.action)?;
        let run = &entry.run;
        let doc = serde_json::to_string(run)?;
        tx.execute("INSERT INTO trials(id,doc,account,agent) VALUES (?1,?2,?3,?4)
            ON CONFLICT(id) DO UPDATE SET doc=excluded.doc,account=excluded.account,agent=excluded.agent",
            params![run.key.id,doc,entry.account,run.agent])?;
        tx.execute(
            "INSERT INTO events VALUES(?1,?2,?3,?4,?5)",
            params![run.key.id, run.key.revision, run.updated, kind, doc],
        )?;
    }
    let reply = view(&tx, copy)?;
    // A lost reply leaves an issued handoff uncertain, never automatically repeatable.
    tx.commit()?;
    Ok(reply)
}

pub fn run(status_only: bool) -> Result<()> {
    if status_only {
        let check = Grok.check(&nonce()?).check;
        println!(
            "{}",
            serde_json::json!({"v":1,"reason":check.state.label(),"check":check,"automatic_dispatch":false})
        );
        return Ok(());
    }
    let mut input = Vec::new();
    io::stdin().take(8193).read_to_end(&mut input)?;
    if input.len() > 8192 {
        return Err("Mac trial request too large.".into());
    }
    let request = serde_json::from_slice(&input).map_err(|_| "Invalid Mac trial data.")?;
    let result = apply(&mut open()?, &Grok, request)?;
    println!("{}", serde_json::to_string(&result)?);
    Ok(())
}

#[cfg(test)]
mod tests;
