use std::path::PathBuf;

use design_messages::AgentId;
use file_ports::Files;
use grammar::Grammar;
use grammar::bound::Bound;
use grammar::lines::Lines;
use invariants::Ignoring;
use json_ports::{Json, Lenient};
use store_ports::Store;
use transcript_ports::SessionId;

use super::super::Ground;
use crate::cli::request::Place;
use crate::cli::request::ignored::Ignored;
use newtype::Wrapping;
use transcript_ports::Body;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bounds {
    worktree: Place,
    roots: Vec<Place>,
}

#[derive(Debug, serde::Deserialize)]
struct Record {
    #[serde(default)]
    message: Option<Message>,
}

#[derive(Debug, serde::Deserialize)]
struct Message {
    content: Lenient<Body>,
}

#[derive(Debug, Default)]
pub struct Briefed {
    worktree: Option<Place>,
    shared: Vec<Place>,
}

impl Bounds {
    const DEVICE: &'static str = "/dev/null";

    pub fn briefed<F: Files, S: Store>(
        ground: &Ground<'_, F, S>,
        session: &SessionId,
        agent: &AgentId,
    ) -> Option<Bounds> {
        let text = ground.files().read_text(ground.subagent(session, agent).inner()).ignoring(Ignored::Unbriefed)?;
        let records: Vec<String> = Lines::from(text.read()).into_iter().collect();
        let briefed = records.iter().rev().find_map(|line| {
            let record: Record = Json::read(line).ignoring(Ignored::Unbriefed)?;
            Briefed::told(record.message?.content.read()?)
        })?;
        let worktree = briefed.worktree?;
        let fixed = ground.scratchpad(session).into_iter().chain([Place::new(PathBuf::from(Self::DEVICE))]);
        let roots = [worktree.clone()].into_iter().chain(briefed.shared).chain(fixed).collect();
        Some(Bounds { worktree, roots })
    }

    pub fn outside<'place>(&self, place: &'place Place) -> Option<&'place Place> {
        self.roots.iter().find_map(|root| place.under(root)).map_or(Some(place), |_inside| None)
    }

    pub fn worktree(&self) -> &Place {
        &self.worktree
    }
}

impl Briefed {
    pub fn told(body: &Body) -> Option<Briefed> {
        let lines = Lines::from(AsRef::<str>::as_ref(body));
        let briefed = lines.into_iter().fold(Briefed::default(), |briefed, line| match Bound::read(&line) {
            Some(Bound::Worktree(path)) => Briefed { worktree: Some(Place::new(PathBuf::from(path))), ..briefed },
            Some(Bound::Shared(path)) => {
                let shared = briefed.shared.into_iter().chain([Place::new(PathBuf::from(path))]).collect();
                Briefed { shared, ..briefed }
            }
            None => briefed,
        });
        briefed.worktree.is_some().then_some(briefed)
    }
}
