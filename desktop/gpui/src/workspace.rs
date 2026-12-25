//! Presentation state for an offline GPUI session. All replay text passes through the engine.
use crate::decision::{Decision, Excerpt};
use formation::Session;
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
pub struct Catalog {
    pub apps: Vec<Skill>,
    pub models: Vec<Model>,
    pub sources: Vec<Source>,
}
#[derive(Deserialize)]
pub struct Source {
    pub text: String,
    pub id: String,
    pub name: String,
}
#[derive(Deserialize)]
pub struct Model {
    pub provider: String,
    pub id: String,
    pub name: String,
    pub access: String,
    pub color: String,
}
#[derive(Deserialize)]
pub struct Skill {
    pub steps: [String; 3],
    pub instruction: String,
    pub id: String,
    pub name: String,
    pub summary: String,
    pub question: String,
    pub sources: Vec<String>,
    pub answers: Vec<Answer>,
}
#[derive(Deserialize)]
pub struct Answer {
    pub title: String,
    pub note: String,
}

#[derive(Default)]
pub struct Lane {
    run: u32,
    pub text: String,
    pub state: Status,
}
#[derive(Default, PartialEq, Eq, Clone, Copy, Debug)]
pub enum Status {
    #[default]
    Idle,
    Streaming,
    Complete,
    Stopped,
    Error,
}

pub struct Workspace {
    pub catalog: Catalog,
    pub skill: usize,
    pub direct: bool,
    pub models: [usize; 3],
    pub count: usize,
    pub question: String,
    pub step: usize,
    pub team_running: bool,
    pub lanes: [Lane; 2],
    pub sources: Vec<String>,
    pub draft: Vec<Excerpt>,
    pub error: Option<String>,
    session: Session,
    run: u32,
}

impl Default for Workspace {
    fn default() -> Self {
        let catalog: Catalog = serde_json::from_str(formation::CATALOG).expect("bundled examples");
        let question = catalog.apps[0].question.clone();
        let sources = catalog.apps[0].sources.clone();
        Self {
            catalog,
            question,
            sources,
            skill: 0,
            direct: false,
            models: [0, 1, 3],
            count: 2,
            step: 3,
            team_running: false,
            lanes: Default::default(),
            draft: Vec::new(),
            error: None,
            session: Session::default(),
            run: 0,
        }
    }
}

impl Workspace {
    pub fn skill(&self) -> &Skill {
        &self.catalog.apps[self.skill]
    }
    pub fn busy(&self) -> bool {
        self.team_running || self.lanes.iter().any(|l| l.state == Status::Streaming)
    }
    pub fn reset(&mut self) {
        for i in 0..2 {
            self.stop(i);
        }
        self.lanes = Default::default();
        self.team_running = false;
        self.step = 3;
        self.error = None;
    }
    pub fn select(&mut self, index: usize) {
        self.reset();
        self.skill = index;
        self.direct = false;
        self.question = self.skill().question.clone();
        self.sources = self.skill().sources.clone();
        self.draft.clear();
    }
    pub fn choose(&mut self, slot: usize, model: usize) {
        self.reset();
        if let Some(old) = self.models.iter().position(|&m| m == model) {
            self.models.swap(slot, old);
        } else {
            self.models[slot] = model;
        }
    }
    pub fn mode(&mut self, count: usize) {
        self.reset();
        self.count = count;
    }
    pub fn prepare(&mut self, input: &str) -> Value {
        if self.count == 3 {
            return Value::Null;
        }
        let prompt = if input.trim().is_empty() {
            &self.question
        } else {
            input.trim()
        };
        let frame = self.input_frame("prepare", prompt);
        self.session.handle(&frame)["data"]["packet"].take()
    }
    fn input_frame(&self, op: &str, prompt: &str) -> String {
        let models: Vec<_> = self.models[..self.count]
            .iter()
            .map(|&i| &self.catalog.models[i].id)
            .collect();
        json!({"v":1,"run":self.run.to_string(),"op":op,"input":{
            "app":self.skill().id,"direct":self.direct,"models":models,
            "prompt":prompt,"sources":self.sources
        }})
        .to_string()
    }
    pub fn start(&mut self) {
        self.reset();
        if self.question.is_empty() {
            return;
        }
        if self.count == 3 {
            self.step = 0;
            self.team_running = true;
        } else {
            self.launch(None);
        }
    }
    pub fn retry(&mut self, i: usize) {
        if i >= self.count || self.count == 3 || self.question.is_empty() {
            return;
        }
        self.stop(i);
        self.launch(Some(i));
    }
    fn launch(&mut self, only: Option<usize>) {
        self.run += 1;
        let reply = self
            .session
            .handle(&self.input_frame("start", &self.question));
        let ok = reply["data"]["accepted"] == true;
        self.error = (!ok).then(|| format!("Replay unavailable · {}", reply["error"]));
        for (i, lane) in self.lanes[..self.count].iter_mut().enumerate() {
            if only.is_some_and(|target| target != i) {
                continue;
            }
            *lane = Lane {
                run: self.run,
                text: String::new(),
                state: if ok { Status::Streaming } else { Status::Error },
            };
        }
    }
    pub fn preview(&mut self) {
        if self.count != 3 && !self.question.is_empty() {
            self.start();
            while self.busy() {
                self.tick();
            }
        }
    }
    pub fn stop_all(&mut self) {
        self.team_running = false;
        for i in 0..2 {
            self.stop(i);
        }
    }
    pub fn excerpt(&self, i: usize) -> Option<Excerpt> {
        let quote = if self.count == 3 && i < self.step {
            self.skill().steps[i].clone()
        } else if self.count <= 2 && i < self.count && self.lanes[i].state == Status::Complete {
            self.lanes[i].text.clone()
        } else {
            return None;
        };
        Some(Excerpt {
            model: self.catalog.models[self.models[i]].name.clone(),
            quote,
        })
    }
    pub fn decision(&self, title: String, note: String) -> Decision {
        Decision {
            title,
            question: self.question.clone(),
            files: self
                .catalog
                .sources
                .iter()
                .filter(|file| self.sources.contains(&file.id))
                .map(|file| file.name.clone())
                .collect(),
            excerpts: self.draft.clone(),
            note,
        }
    }
    pub fn stop(&mut self, i: usize) {
        if self.lanes[i].state != Status::Streaming {
            return;
        }
        let reply = self.session.handle(
            &json!({"v":1,"run":self.lanes[i].run.to_string(),"op":"cancel","lane":i}).to_string(),
        );
        self.lanes[i].state = if reply["data"]["status"] == "cancelled" {
            Status::Stopped
        } else {
            Status::Error
        };
    }
    pub fn tick(&mut self) {
        if self.team_running {
            self.step += 1;
            self.team_running = self.step < 3;
            return;
        }
        for (i, lane) in self.lanes.iter_mut().enumerate() {
            if lane.state != Status::Streaming {
                continue;
            }
            let reply = self.session.handle(
                &json!({"v":1,"run":lane.run.to_string(),"op":"read",
                "lane":i,"offset":lane.text.chars().count()})
                .to_string(),
            );
            let chunk = &reply["data"];
            lane.text
                .push_str(chunk["delta"].as_str().unwrap_or_default());
            lane.state = match chunk["status"].as_str() {
                Some("complete") => Status::Complete,
                Some("streaming") => Status::Streaming,
                Some("cancelled") => Status::Stopped,
                _ => Status::Error,
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cancelling_one_lane_preserves_partial_output_and_the_other_lane() {
        let mut w = Workspace::default();
        w.start();
        w.tick();
        w.stop(0);
        let part = w.lanes[0].text.clone();
        for _ in 0..50 {
            w.tick()
        }
        assert!(!part.is_empty());
        assert_eq!(w.lanes[0].text, part);
        assert_eq!(w.lanes[0].state, Status::Stopped);
        assert_eq!(w.lanes[1].state, Status::Complete);
        w.start();
        w.select(1);
        assert!(!w.busy());
        assert!(w.lanes[0].text.is_empty());
    }
    #[test]
    fn same_prompt_survives_model_and_mode_changes() {
        let mut w = Workspace::default();
        let packet = w.prepare("");
        w.mode(1);
        w.choose(0, 1);
        w.mode(2);
        assert_ne!(w.models[0], w.models[1]);
        assert_eq!(w.prepare(""), packet);
        w.direct = true;
        assert!(w.prepare("").get("instruction").is_none());
    }

    #[test]
    fn retry_does_not_restart_or_cancel_the_other_lane() {
        let mut w = Workspace::default();
        w.start();
        w.tick();
        w.stop(0);
        let other = w.lanes[1].run;
        w.retry(0);
        w.tick();
        assert_ne!(other, w.lanes[0].run);
        assert_eq!(other, w.lanes[1].run);
        assert_eq!(w.lanes[1].text.chars().count(), 12);
        w.stop(1);
        while w.busy() {
            w.tick()
        }
        assert_eq!(w.lanes[1].state, Status::Stopped);
        assert_eq!(w.lanes[0].state, Status::Complete);
        assert!(w.excerpt(1).is_none());
    }
    #[test]
    fn handoffs_stop_and_decisions_survive_route_changes() {
        let mut w = Workspace::default();
        w.mode(3);
        w.choose(0, 3);
        assert_eq!(w.models, [3, 1, 0]);
        w.start();
        w.tick();
        w.stop_all();
        w.tick();
        assert_eq!(w.step, 1);
        assert!(w.excerpt(1).is_none());
        w.draft.push(w.excerpt(0).unwrap());
        w.start();
        while w.busy() {
            w.tick()
        }
        assert!(w.excerpt(2).is_some());
        w.mode(1);
        let d = w.decision("Saved".into(), "Ship".into());
        w.select(1);
        assert_eq!(d.excerpts[0].model, "Qwen");
        assert_eq!(d.files, ["architecture.md", "workspace-policy.md"]);
        assert_eq!(w.prepare("next")["prompt"], "next");
    }
}
