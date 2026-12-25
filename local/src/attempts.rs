//! Metadata is loaded with a live chat. Read at most two answer bodies on demand.
use crate::{
    Result, Store,
    protocol::{Attempt, Event},
};
use rusqlite::params;

impl Store {
    pub fn attempts(&self, id: i64) -> Result<Vec<Attempt>> {
        // Prefer the original over a copy, or its oldest surviving snapshot.
        let mut q=self.db.prepare(
            "WITH versions AS (
                SELECT l.turn,l.thread,l.origin,l.attempt,l.model,
                       coalesce(l.source_turn,l.turn) AS source,
                       row_number() OVER (PARTITION BY coalesce(l.source_turn,l.turn) ORDER BY l.turn) AS copy
                  FROM live_routes anchor
                  JOIN threads current ON current.id=anchor.thread
                  JOIN live_routes l ON l.series=anchor.series AND l.origin=anchor.origin
                  JOIN threads owner ON owner.id=l.thread AND owner.project=current.project
                 WHERE anchor.thread=? AND current.project=?
            )
            SELECT v.origin,v.source,v.thread,v.attempt,v.model,t.state,
                   datetime(t.created,'unixepoch','localtime'),t.duration_ns
              FROM versions v JOIN turns t ON t.id=v.turn AND t.thread=v.thread
             WHERE v.copy=1 ORDER BY v.source")?;
        Ok(q.query_map(params![id, self.active()?], |r| {
            Ok(Attempt {
                origin: r.get(0)?,
                turn: r.get(1)?,
                chat: r.get(2)?,
                number: r.get(3)?,
                model: r.get(4)?,
                state: r.get(5)?,
                started: r.get(6)?,
                duration_ns: r.get(7)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
    }

    pub fn compare_attempts(&self, id: i64, turns: [i64; 2]) -> Result<Event> {
        let attempts = self.attempts(id)?;
        let get = |turn| {
            attempts
                .iter()
                .find(|a| a.turn == turn)
                .ok_or("Reopen the saved comparison")
        };
        let a = get(turns[0])?;
        let b = get(turns[1])?;
        if a.origin != b.origin || a.number >= b.number {
            return Err(
                "Choose two different attempts from the same provider in time order".into(),
            );
        }
        let mut q=self.db.prepare("SELECT t.prompt,t.answer FROM live_routes l JOIN turns t ON t.id=l.turn AND t.thread=l.thread
            WHERE l.thread=? AND coalesce(l.source_turn,l.turn)=?")?;
        let mut read = |a: &Attempt| {
            q.query_row(params![a.chat, a.turn], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })
        };
        let (prompt, before) = read(a)?;
        let (other, after) = read(b)?;
        if prompt != other {
            return Err("These questions differ".into());
        }
        Ok(Event::AttemptDiff {
            turns,
            answers: [before, after],
        })
    }
}
