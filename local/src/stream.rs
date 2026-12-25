//! Keep the UI's committed-prefix guarantee under concurrent token bursts.
//! Never wait to fill a batch, reorder output, or batch non-text events.
use crate::{Result, Update};
use rusqlite::{Connection, params};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::Receiver,
};

const FRAME_LIMIT: usize = 16;
const BYTE_LIMIT: usize = 32 * 1024;
type Chunk = (usize, String);

pub fn ready(
    first: Chunk,
    rx: &Receiver<Update>,
    cancelled: &[AtomicBool; 4],
    lookahead: &mut Option<Update>,
) -> Vec<Chunk> {
    let mut bytes = first.1.len();
    let mut batch = vec![first];
    while batch.len() < FRAME_LIMIT
        && bytes < BYTE_LIMIT
        && !cancelled.iter().any(|flag| flag.load(Ordering::Acquire))
    {
        match rx.try_recv() {
            Ok(Update::Text(lane, text)) if text.len() <= BYTE_LIMIT - bytes => {
                bytes += text.len();
                batch.push((lane, text));
            }
            Ok(other) => {
                *lookahead = Some(other);
                break;
            }
            Err(_) => break,
        }
    }
    batch
}

pub fn commit(db: &Connection, pending: &[Option<i64>; 4], batch: &[Chunk]) -> Result<()> {
    // The caller remains the sole writer. A single SQLite update already
    // commits atomically. Within a burst each lane is appended exactly once.
    let append = |turn: i64, text: &str| -> Result<()> {
        let changed = db
            .prepare_cached("UPDATE turns SET answer=answer||? WHERE id=? AND state='streaming'")?
            .execute(params![text, turn])?;
        if changed != 1 {
            return Err("Incoming text no longer belongs to an active answer.".into());
        }
        Ok(())
    };
    if let [(lane, text)] = batch {
        if let Some(turn) = pending[*lane] {
            append(turn, text)?;
        }
        return Ok(());
    }
    let mut per_lane: [Option<String>; 4] = Default::default();
    for (lane, text) in batch {
        if pending[*lane].is_some() {
            per_lane[*lane].get_or_insert_default().push_str(text);
        }
    }
    let tx = db.unchecked_transaction()?;
    for (turn, text) in pending.iter().zip(per_lane) {
        if let (Some(id), Some(text)) = (turn, text) {
            append(*id, &text)?;
        }
    }
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn read_only_the_queued_text_prefix() {
        let (tx, rx) = mpsc::channel();
        let cancelled = [const { AtomicBool::new(false) }; 4];
        let mut ahead = None;
        let first = || (0, "A".to_owned());
        assert_eq!(ready(first(), &rx, &cancelled, &mut ahead), [first()]);
        tx.send(Update::Text(1, "B".into())).unwrap();
        tx.send(Update::Text(0, "∆".into())).unwrap();
        tx.send(Update::Model(1, "model".into())).unwrap();
        tx.send(Update::Text(0, "new".into())).unwrap();
        assert_eq!(
            ready(first(), &rx, &cancelled, &mut ahead),
            [first(), (1, "B".into()), (0, "∆".into())]
        );
        assert!(matches!(ahead.take(), Some(Update::Model(1, _))));
        assert!(matches!(rx.try_recv(),Ok(Update::Text(0,value)) if value=="new"));
        tx.send(Update::Stop(1)).unwrap();
        assert_eq!(ready(first(), &rx, &cancelled, &mut ahead), [first()]);
        assert!(matches!(ahead, Some(Update::Stop(1))));
    }

    #[test]
    fn bound_work_at_cancel_count_and_byte_boundaries() {
        let (tx, rx) = mpsc::channel();
        let cancelled = [const { AtomicBool::new(false) }; 4];
        let mut ahead = None;
        tx.send(Update::Text(1, "B".repeat(BYTE_LIMIT))).unwrap();
        assert_eq!(ready((0, "α".into()), &rx, &cancelled, &mut ahead).len(), 1);
        assert!(matches!(ahead.take(),Some(Update::Text(1,data)) if data.len()==BYTE_LIMIT));
        for _ in 0..FRAME_LIMIT {
            tx.send(Update::Text(0, "New".into())).unwrap();
        }
        let first = || (0, "first".to_owned());
        cancelled[0].store(true, Ordering::Release);
        assert_eq!(ready(first(), &rx, &cancelled, &mut ahead), [first()]);
        cancelled[0].store(false, Ordering::Release);
        assert_eq!(
            ready(first(), &rx, &cancelled, &mut ahead).len(),
            FRAME_LIMIT
        );
        assert_eq!(rx.try_iter().count(), 1);
    }

    #[test]
    fn two_answers_commit_together_or_neither_changes() -> Result<()> {
        let db = Connection::open_in_memory()?;
        db.execute_batch("CREATE TABLE turns(id INTEGER PRIMARY KEY,state TEXT,answer TEXT);
            INSERT INTO turns VALUES(1,'streaming',''),(2,'streaming',''),(3,'complete','retained');")?;
        let read = |id: i64| {
            db.query_row("SELECT answer FROM turns WHERE id=?", [id], |r| {
                r.get::<_, String>(0)
            })
        };
        let pending = [Some(1), Some(2), None, None];
        let batch = [
            (0, "λ".into()),
            (1, "—".into()),
            (2, "ignore".into()),
            (0, "!".into()),
        ];
        commit(&db, &pending, &batch)?;
        commit(&db, &pending, &[(1, "ok".into())])?;
        assert_eq!(read(1)?, "λ!");
        assert_eq!(read(2)?, "—ok");
        let stale = [Some(1), Some(3), None, None];
        assert!(commit(&db, &stale, &batch).is_err());
        assert_eq!(read(1)?, "λ!");
        assert_eq!(read(3)?, "retained");
        Ok(())
    }
}
