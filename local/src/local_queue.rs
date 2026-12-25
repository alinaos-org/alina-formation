//! Scheduling for submitted loopback requests. The worker owns the database.
//! A local client's return releases a slot. It cannot prove daemon shutdown.
use super::{LocalRequest, Ollama, Result, Store, Update, native, ollama, protocol::Origin};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::SyncSender,
    },
    time::Instant,
};

pub struct Sender<'a> {
    pub db: &'a Store,
    pub live: bool,
    pub events: &'a SyncSender<Update>,
    pub cancelled: &'a Arc<[AtomicBool; 4]>,
}

pub struct Waiting {
    request: LocalRequest,
    queued: Instant,
}

impl Sender<'_> {
    pub fn stage(
        &self,
        serial: bool,
        mut requests: Vec<LocalRequest>,
        pending: &[Option<i64>; 4],
        began: &mut [Option<Instant>; 4],
    ) -> Result<Option<Waiting>> {
        let waiting = if serial {
            if self.live || requests.len() != 2 || requests[0].0 != 0 || requests[1].0 != 1 {
                return Err("Invalid local queue.".into());
            }
            Some(Waiting {
                request: requests.pop().unwrap(),
                queued: Instant::now(),
            })
        } else {
            None
        };
        for request in requests {
            let lane = request.0;
            began[lane] = self.start(request, pending[lane].ok_or("Missing staged turn")?, None)?;
        }
        Ok(waiting)
    }

    fn start(
        &self,
        request: LocalRequest,
        turn: i64,
        queued: Option<Instant>,
    ) -> Result<Option<Instant>> {
        let (lane, model, client, messages) = request;
        if self.cancelled[lane].load(Ordering::Acquire) {
            return Ok(None);
        }
        let began = Instant::now();
        let payload = ollama::payload(&model, &messages);
        if self.live {
            native::start(&self.db.db, turn, Origin::Ollama)?;
        } else {
            let tx = self.db.db.unchecked_transaction()?;
            if tx.execute("UPDATE local_outbox SET phase='started' WHERE turn=? AND phase='queued' AND payload=?",
                rusqlite::params![turn,serde_json::to_vec(&payload)?])? != 1 {
                return Err("Invalid dispatch intent".into());
            }
            if let Some(t) = queued {
                let wait = i64::try_from(began.duration_since(t).as_millis())?;
                if tx.execute("UPDATE turn_metrics SET wait_ms=? WHERE turn=? AND serial=1 AND wait_ms IS NULL",
                     rusqlite::params![wait,turn])?!=1 {
                    return Err("Invalid queued timing.".into());
                }
            }
            tx.commit()?;
        }
        let events = self.events.clone();
        let cancelled = self.cancelled.clone();
        std::thread::spawn(move || {
            let result = if cancelled[lane].load(Ordering::Acquire) {
                Err("Stop requested.".to_string())
            } else {
                client
                    .chat(&model, payload, |delta| {
                        if cancelled[lane].load(Ordering::Acquire) {
                            return Err("Stopped".into());
                        }
                        events.send(Update::Text(lane, delta.to_owned()))?;
                        Ok(())
                    })
                    .map_err(|e| e.to_string())
            };
            // Even a cancelled first lane has to release the local slot.
            let _ = events.send(Update::Finished(lane, result));
        });
        Ok(Some(began))
    }
}

impl Waiting {
    // Recheck local-only operation after the potentially long wait. The
    // writer remains responsive to Stop even with a stalled metadata service.
    pub fn recheck(&self, events: &SyncSender<Update>) {
        let lane = self.request.0;
        let model = self.request.1.clone();
        let events = events.clone();
        std::thread::spawn(move || {
            let ready = Ollama::loopback()
                .verify(&model)
                .map(|_| ())
                .map_err(|e| e.to_string());
            let _ = events.send(Update::LocalChecked(lane, ready));
        });
    }

    pub fn admit(self, sender: &Sender<'_>, turn: i64) -> Result<Option<Instant>> {
        sender.start(self.request, turn, Some(self.queued))
    }
}
