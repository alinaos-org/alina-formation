//! One explicit handoff into a fresh text-only model session. No background
//! runner, external write, imported authority or automatic next step.
mod decision;
pub(crate) mod git;
pub(crate) mod goals;
mod manual;
mod packet;
mod passages;
mod patch;
mod review;
pub use review::compare_roles;
pub(crate) mod source;
mod tasks;
mod teams;

use crate::{
    Result, Store, budget, live, native,
    ollama::{self, Ollama},
    protocol::{self, Origin, develop::*},
    snapshot, store,
};
use rusqlite::{Connection, params};

fn scope(db: &Store, project: i64) -> Result<()> {
    if db.active()? != project {
        return Err("Project changed. Choose the project again.".into());
    }
    Ok(())
}

fn link(row: &rusqlite::Row<'_>) -> rusqlite::Result<AnswerLink> {
    Ok(AnswerLink {
        turn: row.get(0)?,
        thread: row.get(1)?,
        title: row.get(2)?,
        state: row.get(3)?,
        model: row.get(4)?,
    })
}

fn recent(db: &Connection, project: i64, task: Option<i64>) -> Result<Vec<AnswerLink>> {
    let mut q=db.prepare("SELECT t.id,h.id,h.title,t.state,coalesce(l.model,h.model) FROM role_runs r
        JOIN threads h ON r.thread=h.id JOIN turns t ON t.thread=h.id
        LEFT JOIN live_routes l ON l.thread=h.id AND t.id=l.turn LEFT JOIN task_runs b ON b.thread=h.id WHERE h.project=?1 AND (?2 IS NULL OR b.task=?2) AND (l.turn IS NOT NULL OR r.manual_reply_hash IS NOT NULL) ORDER BY t.id DESC LIMIT 30")?;
    let recent = q
        .query_map(params![project, task], link)?
        .collect::<rusqlite::Result<_>>()?;
    Ok(recent)
}

fn dashboard(db: &Store) -> Result<Home> {
    let project = db.active()?;
    let name = db
        .db
        .query_row("SELECT name FROM projects WHERE id=?", [project], |r| {
            r.get(0)
        })?;
    let teams = teams::list(&db.db, project)?;
    let recent = recent(&db.db, project, None)?;
    let newest = teams
        .first()
        .map(|t| teams::get(&db.db, project, t.id).map(|v| v.1))
        .transpose()?;
    Ok(Home {
        goals: goals::read(&db.db, project)?,
        project,
        name,
        teams,
        newest,
        recent,
    })
}

fn home(db: &Store) -> Result<View> {
    Ok(View::Home {
        home: dashboard(db)?,
    })
}

// A private follow-up is never a selectable peer. The caller must already
// know the exact saved answer in the current project.
fn read_answer(db: &Connection, project: i64, turn: i64) -> Result<Answer> {
    let (link, text, problem, prompt, hash, team_revision, task)=db.query_row(
        "SELECT t.id,h.id,h.title,t.state,coalesce(l.model,c.model,CASE t.lane WHEN 0 THEN h.model ELSE h.second_model END),
                t.answer,l.problem,t.prompt,coalesce(r.packet_hash,k.packet_hash),r.team_revision,d.id,d.revision
         FROM turns t JOIN threads h ON t.thread=h.id
         LEFT JOIN live_routes l ON l.turn=t.id AND l.thread=t.thread
         LEFT JOIN comparison_sources c ON c.turn=t.id AND c.thread=t.thread
         LEFT JOIN role_copies k ON k.turn=t.id AND k.thread=h.id
         LEFT JOIN role_runs r ON r.thread=h.id
         LEFT JOIN task_runs w ON w.thread=coalesce(k.source_chat,h.id)
         LEFT JOIN dev_tasks d ON d.id=w.task AND d.revision=w.revision AND d.project=h.project
         WHERE h.project=? AND t.id=? AND NOT EXISTS(SELECT 1 FROM followups f WHERE f.turn=t.id)",
        params![project,turn], |r|Ok((link(r)?,r.get(5)?,r.get(6)?,r.get::<_,String>(7)?,r.get::<_,Option<String>>(8)?,r.get(9)?,
         if let Some(id)=r.get::<_,Option<i64>>(10)? {Some(TaskKey{id,revision:r.get(11)?})}else{None})))
        .map_err(|_| "Reopen a saved original answer from this project.")?;
    let (brief, member) = if let Some(hash) = hash {
        let data = packet::load(&prompt, &hash)?;
        (Some(data.brief), Some(data.member))
    } else {
        (None, None)
    };
    Ok(Answer {
        link,
        task,
        text,
        problem,
        brief,
        member,
        team_revision,
    })
}

pub fn handle(db: &mut Store, request: Operation) -> Result<View> {
    use Operation::*;
    match request {
        Home => home(db),
        Goals { project } => {
            scope(db, project)?;
            Ok(View::Goals {
                project,
                book: goals::read(&db.db, project)?,
            })
        }
        GoalBrief { project, detail } => goals::brief(db, project, detail),
        SaveGoals {
            project,
            previous,
            plan,
        } => goals::save(db, project, previous, *plan),
        Tools => Ok(manual::tools()),
        Suggest {
            project,
            task,
            mode,
            enabled,
            local,
        } => {
            scope(db, project)?;
            let preview = crate::advise::check(
                db,
                project,
                task,
                mode,
                enabled,
                local.as_ref(),
                protocol::GEMINI_MODELS[1],
            )?;
            Ok(View::Suggestions {
                preview: Box::new(preview),
            })
        }
        FindDecisions {
            project,
            query,
            page,
        } => decision::list(db, project, query, page),
        DecisionSource { project, key } => decision::open(db, project, key),
        Tasks {
            project,
            query,
            page,
        } => tasks::list(db, project, query, page),
        SaveTask {
            project,
            previous,
            request_id,
            data,
        } => tasks::save(db, project, previous, request_id, *data),
        ReadTask { project, key } => tasks::open(db, project, key),
        DeleteTask {
            project,
            key,
            confirmed,
        } => tasks::remove(db, project, key, confirmed),
        ReviewCurrent { project, thread } => {
            scope(db, project)?;
            let items = passages::current(&db.db, project, thread)?;
            let mut preview = review::summarize(db, project, items, None)?;
            preview.comparison = Some(thread);
            Ok(View::CurrentReplies {
                home: Box::new(dashboard(db)?),
                preview: Box::new(preview),
            })
        }
        PreviewReview { project, turns } => Ok(View::Review {
            preview: Box::new(review::prepare(db, project, &turns, None)?),
        }),
        RecordManual {
            draft,
            ticket,
            share_evidence_confirmed,
            confirmed_manual,
            reply,
        } => manual::record(
            db,
            draft,
            ticket,
            confirmed_manual,
            share_evidence_confirmed,
            reply,
        ),
        PreviewPatch { request } => Ok(View::Patch {
            preview: Box::new(patch::preview(db, &request, None)?),
        }),
        ExportPatch {
            request,
            ticket,
            destination,
        } => patch::export(db, &request, ticket, destination),
        Browse { project, location } => {
            scope(db, project)?;
            Ok(View::Listing {
                listing: Box::new(source::list(location)?),
            })
        }
        ReadFile { project, query } => {
            scope(db, project)?;
            Ok(View::Source {
                page: Box::new(source::read(query)?),
            })
        }
        Version { project, revision } => {
            scope(db, project)?;
            teams::version(&db.db, project, revision)
        }
        SaveTeam {
            project,
            parent,
            team,
        } => {
            scope(db, project)?;
            teams::save(&mut db.db, project, parent, team)
        }
        DeleteTeam {
            project,
            latest,
            confirm_name,
        } => {
            scope(db, project)?;
            teams::delete(&mut db.db, project, latest, &confirm_name)?;
            home(db)
        }
        ReadAnswer { project, turn } => {
            scope(db, project)?;
            Ok(View::Answer {
                answer: Box::new(read_answer(&db.db, project, turn)?),
                home: Box::new(dashboard(db)?),
            })
        }
        Preview { draft } => Ok(View::Preview {
            preview: packet::prepare(db, &draft, None)?,
        }),
        CopyPacket {
            draft,
            ticket,
            share_evidence_confirmed,
        } => {
            let preview = packet::confirmed(db, &draft, &ticket, share_evidence_confirmed)?;
            Ok(View::Copied { text: preview.text })
        }
    }
}

fn route(r: Recipient) -> Result<Origin> {
    match r {
        Recipient::ClaudeCode => Ok(Origin::ClaudeCode),
        Recipient::Gemini => Ok(Origin::Gemini),
        Recipient::Codex => Ok(Origin::Codex),
        Recipient::Ollama => Ok(Origin::Ollama),
        _ => Err("Manual transfer only. Formation cannot dispatch to this tool.".into()),
    }
}

pub fn run(db: &mut Store, delivery: Delivery, intent: &store::Intent) -> Result<()> {
    let Delivery {
        draft,
        ticket,
        included_only_confirmed,
        share_evidence_confirmed,
    } = delivery;
    if ticket.request_id != intent.key {
        return Err("The request does not match its reviewed handoff.".into());
    }
    let origin = route(draft.member.provider)?;
    if included_only_confirmed != (origin != Origin::Ollama) {
        return Err(
            "Review the recipient and confirm included coverage for a subscription send.".into(),
        );
    }
    let preview = packet::confirmed(db, &draft, &ticket, share_evidence_confirmed)?;
    let source = packet::load(&preview.text, &preview.digest)?.file;
    let prior = draft.prior.as_ref().map(|x| x.turn);
    let (mut requests, mut routes) = (vec![], vec![]);
    let mut targets = Vec::new();
    if let Some(model) = draft.local {
        let messages = ollama::messages(vec![], &preview.text)?;
        let client = Ollama::loopback();
        let cost = client.verify(&model)?;
        budget::authorize_local(&mut db.db, draft.project, &[cost])?;
        targets.push((origin, model.name.clone(), model.digest.clone()));
        requests.push((0, model, client, messages));
    } else {
        let policy = native::read(&db.db)?;
        for (i, r) in recipients(draft.member.provider, &draft.also)?
            .into_iter()
            .enumerate()
        {
            let origin = route(r)?;
            native::check(&policy, origin, 1)?;
            let name = match origin {
                Origin::Codex => "ChatGPT default",
                Origin::ClaudeCode => "Claude Code default",
                Origin::Gemini => protocol::GEMINI_MODELS[1],
                _ => return Err("Unsupported recipient.".into()),
            };
            targets.push((origin, name.to_owned(), String::new()));
            routes.push((
                i,
                live::Route {
                    origin,
                    name: name.into(),
                    prompt: preview.text.clone(),
                },
            ));
        }
    }
    let (_, name, digest) = targets.first().ok_or("Select a recipient.")?;
    // All provenance, inputs and the receipt precede a start marker. An
    // uncertain attempt never causes the next member to receive a prompt.
    let tx = db.db.transaction()?;
    let title = format!(
        "{} · {}",
        draft.member.role,
        store::auto_title(&draft.brief.objective)
    );
    tx.execute(
        "INSERT INTO threads(project,title,model,digest) VALUES(?,?,?,?)",
        params![draft.project, title, name, digest],
    )?;
    let thread = tx.last_insert_rowid();
    for (i, (origin, name, digest)) in targets.iter().enumerate() {
        tx.execute(
            "INSERT INTO turns(thread,prompt,state) VALUES(?,?,'streaming')",
            params![thread, preview.text],
        )?;
        let turn = tx.last_insert_rowid();
        let task = draft.suggestion.map(|s| s.task).or(intent.task);
        crate::scores::stage(&tx, turn, task, &preview.text, false)?;
        if let Some(suggestion) = draft.suggestion {
            crate::route_notes::save(&tx, turn, suggestion.note)?;
        }
        tx.execute(
            "INSERT INTO live_routes(thread,position,turn,origin,model,digest,series)
            VALUES(?1,?2,?3,?4,?5,?6,?1)",
            params![thread, i as i64, turn, origin.code(), name, digest],
        )?;
    }
    tx.execute(
        "INSERT INTO role_runs(thread,team_revision,input_turn,packet_hash,destinations) VALUES(?,?,?,?,?)",
        params![thread, draft.team_revision, prior, preview.digest, targets.len() as i64],
    )?;
    tasks::attach(&tx, thread, draft.task)?;
    passages::attach(
        &tx,
        thread,
        draft.project,
        draft.passages.as_ref(),
        &preview.digest,
    )?;
    link_sources(&tx, thread, draft.project, prior, source)?;
    decision::attach(
        &tx,
        draft.project,
        thread,
        draft.decision.as_ref(),
        &preview.digest,
    )?;
    native::stage(&tx, thread, intent)?;
    tx.commit()?;
    crate::stream(db, thread, requests, routes)
}

fn link_sources(
    tx: &Connection,
    thread: i64,
    project: i64,
    prior: Option<i64>,
    source: Option<packet::Selected>,
) -> Result<()> {
    if let Some(prior) = prior {
        tx.execute(
            "INSERT INTO source_spans(thread,sha256)
           SELECT DISTINCT ?1,s.sha256 FROM source_spans s JOIN turns t ON t.thread=s.thread
           JOIN threads h ON h.id=s.thread WHERE t.id=?2 AND h.project=?3",
            params![thread, prior, project],
        )?;
    }
    if let Some(file) = source {
        tx.execute(
            "INSERT INTO source_spans(thread,sha256) SELECT ?1,?2
                WHERE NOT EXISTS (SELECT 1 FROM source_spans WHERE thread=?1 AND sha256=?2)",
            params![thread, file.sha256],
        )?;
    }
    Ok(())
}

pub fn validate_storage(db: &Connection) -> Result<()> {
    teams::check(db)?;
    packet::check(db)?;
    review::check(db)?;
    tasks::check(db)?;
    goals::check(db)
}
