//! Metadata-only discovery and user-supplied replies. Nothing in this adapter
//! can start a process, probe a service, use a credential or claim execution.
use super::*;
use std::{env, os::unix::fs::PermissionsExt};

pub(super) fn tools() -> View {
    let search = env::var_os("PATH").unwrap_or_default();
    let dirs = env::split_paths(&search)
        .filter(|p| p.is_absolute())
        .take(128)
        .collect::<Vec<_>>();
    let found = Recipient::ALL
        .into_iter()
        .filter(|r| {
            r.command_name().is_some_and(|name| {
                dirs.iter().any(|d| {
                    d.join(name)
                        .metadata()
                        .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
                })
            })
        })
        .collect();
    View::Tools { found }
}

pub(super) fn label(r: Recipient) -> String {
    format!("{} · pasted", r.label())
}

pub(super) fn reply_hash(text: &str) -> Result<String> {
    validate_manual_reply(text)?;
    Ok(snapshot::hash(text.as_bytes()))
}

pub(super) fn record(
    db: &mut Store,
    draft: Draft,
    ticket: Ticket,
    confirmed: bool,
    share: bool,
    reply: String,
) -> Result<View> {
    if !confirmed
        || !draft.member.provider.manual()
        || !draft.also.is_empty()
        || draft.local.is_some()
    {
        return Err(
            "Confirm a manual reply for one external tool. Live clients use their own results."
                .into(),
        );
    }
    let answer_hash = reply_hash(&reply)?;
    let reviewed = packet::for_recording(db, &draft, &ticket, share)?;
    if reviewed.text.trim() == reply.trim() {
        return Err("Paste a reply instead of the outgoing handoff.".into());
    }
    let source = packet::load(&reviewed.text, &reviewed.digest)?.file;
    let title = format!(
        "{} · {}",
        draft.member.role,
        store::auto_title(&draft.brief.objective)
    );
    let receipt = snapshot::hash(&serde_json::to_vec(&(
        "formation.pasted/1",
        &ticket.binding,
        &reviewed.digest,
        &answer_hash,
    ))?);
    let tx = db.db.transaction()?;
    tx.execute(
        "INSERT INTO threads(project,title,model,digest) VALUES(?,?,?,'')",
        params![draft.project, title, label(draft.member.provider)],
    )?;
    let thread = tx.last_insert_rowid();
    tx.execute(
        "INSERT INTO turns(thread,prompt,answer,state) VALUES(?,?,?,'complete')",
        params![thread, reviewed.text, reply],
    )?;
    let turn = tx.last_insert_rowid();
    tx.execute("INSERT INTO role_runs(thread,team_revision,input_turn,packet_hash,manual_reply_hash) VALUES(?,?,?,?,?)",
        params![thread,draft.team_revision,draft.prior.as_ref().map(|p|p.turn),reviewed.digest,answer_hash])?;
    tasks::attach(&tx, thread, draft.task)?;
    passages::attach(
        &tx,
        thread,
        draft.project,
        draft.passages.as_ref(),
        &reviewed.digest,
    )?;
    link_sources(
        &tx,
        thread,
        draft.project,
        draft.prior.as_ref().map(|p| p.turn),
        source,
    )?;
    decision::attach(
        &tx,
        draft.project,
        thread,
        draft.decision.as_ref(),
        &reviewed.digest,
    )?;
    // Replays and deleted exchanges cannot create a second copy, even if the
    // renderer lost this acknowledgement. No native or local outbox row.
    tx.execute(
        "INSERT INTO receipts(request_id,body_hash,thread) VALUES(?,?,?)",
        params![ticket.request_id, receipt, thread],
    )?;
    tx.commit()?;
    Ok(View::Answer {
        answer: Box::new(read_answer(&db.db, draft.project, turn)?),
        home: Box::new(dashboard(db)?),
    })
}
