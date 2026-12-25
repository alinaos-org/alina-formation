//! Record which rule the desktop says the owner confirmed. Never authorize a
//! route, select a client, rescore a decision or restore a permission from this.
use crate::{Result, protocol::*};
use rusqlite::{Connection, params};
use std::collections::BTreeMap;

pub fn validate(req: &Request) -> Result<Option<RouteNote>> {
    let invalid = "Route annotation does not match this new request. Check the route again.";
    let (note, task, prompt, selected) = match &req.command {
        Command::Send {
            route: Some(note),
            project: Some(_),
            id: None,
            lane: 0,
            task: Some(task),
            prompt,
            ..
        } => (note, task, prompt, Origin::Ollama),
        Command::Ask {
            route: Some(note),
            task: Some(task),
            codex,
            claude: false,
            gemini,
            prompt,
            ..
        } => {
            let selected = match (*codex, gemini.is_some()) {
                (true, false) => Origin::Codex,
                (false, true) => Origin::Gemini,
                _ => return Err(invalid.into()),
            };
            (note, task, prompt, selected)
        }
        Command::Ask { route: Some(_), .. } | Command::Send { route: Some(_), .. } => {
            return Err(invalid.into());
        }
        _ => return Ok(None),
    };
    if req.v != 2
        || (!note.manual_task && TaskKind::detect(prompt) != *task)
        || !RouteNote::consistent(*note, *task, selected)
    {
        return Err(invalid.into());
    }
    Ok(Some(*note))
}

pub fn save(db: &Connection, turn: i64, note: RouteNote) -> Result<()> {
    db.execute(
        "INSERT INTO route_notes(turn,note) VALUES(?,?)",
        params![turn, serde_json::to_string(&note)?],
    )?;
    Ok(())
}

// Load separately. The evidence reader used to choose future routes does
// not access this table. A previous choice is never a vote.
pub fn load(
    db: &Connection,
    project: i64,
    seconds: Option<i64>,
) -> Result<BTreeMap<i64, RouteNote>> {
    let mut q = db.prepare(
        "SELECT n.turn,n.note FROM route_notes n JOIN turns t ON n.turn=t.id
         JOIN threads h ON h.id=t.thread
         WHERE h.project=?1 AND (?2 IS NULL OR t.created>unixepoch()-?2)",
    )?;
    let mut rows = q.query(params![project, seconds])?;
    let mut notes = BTreeMap::new();
    while let Some(row) = rows.next()? {
        let raw = row.get::<_, String>(1)?;
        notes.insert(row.get(0)?, serde_json::from_str(&raw)?);
    }
    Ok(notes)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mode_can_only_explain_a_compatible_destination() {
        let base = RouteNote {
            mode: RouteMode::Balanced,
            baseline: Origin::Gemini,
            paired: 0,
            manual_task: false,
            used_history: false,
        };
        let all = [
            Origin::Ollama,
            Origin::Codex,
            Origin::Gemini,
            Origin::ClaudeCode,
            Origin::Claude,
            Origin::Chatgpt,
        ];
        for destination in all {
            for task in TaskKind::ALL {
                for mode in [
                    RouteMode::Balanced,
                    RouteMode::TaskFirst,
                    RouteMode::Allowance,
                    RouteMode::Speed,
                    RouteMode::Quality,
                ] {
                    let note = RouteNote { mode, ..base };
                    assert_eq!(
                        RouteNote::consistent(note, task, destination),
                        destination == base.baseline
                    );
                    for count in [0, 1, 7, 8, 9, 512, 513, u16::MAX] {
                        let route = RouteNote {
                            used_history: true,
                            paired: count,
                            ..note
                        };
                        let supported = matches!(
                            task,
                            TaskKind::Code
                                | TaskKind::Engineering
                                | TaskKind::Planning
                                | TaskKind::Research
                                | TaskKind::Math
                                | TaskKind::Writing
                        ) && (8..=512).contains(&count)
                            && matches!(mode, RouteMode::Speed | RouteMode::Quality)
                            && matches!(
                                destination,
                                Origin::Codex | Origin::Ollama | Origin::Gemini
                            );
                        assert_eq!(RouteNote::consistent(route, task, destination), supported);
                    }
                }
                let local = RouteNote {
                    mode: RouteMode::LocalOnly,
                    baseline: Origin::Ollama,
                    ..base
                };
                assert_eq!(
                    RouteNote::consistent(local, task, destination),
                    destination == Origin::Ollama
                );
                assert!(!RouteNote::consistent(
                    RouteNote {
                        used_history: true,
                        ..local
                    },
                    task,
                    destination
                ));
            }
        }
    }
}
