use std::path::{Path, PathBuf};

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
use crate::cli::request::ignored::Ignored;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bounds {
    worktree: PathBuf,
    roots: Vec<PathBuf>,
}

#[derive(Debug, serde::Deserialize)]
struct Record {
    #[serde(default)]
    message: Option<Message>,
}

#[derive(Debug, serde::Deserialize)]
struct Message {
    content: Lenient<String>,
}

#[derive(Debug, Default)]
pub struct Briefed {
    worktree: Option<PathBuf>,
    shared: Vec<PathBuf>,
}

impl Bounds {
    const DEVICE: &'static str = "/dev/null";

    pub fn briefed<F: Files, S: Store>(
        ground: &Ground<'_, F, S>,
        session: &SessionId,
        agent: &AgentId,
    ) -> Option<Bounds> {
        let text = ground.files().read_text(&ground.subagent(session, agent)).ignoring(Ignored::Unbriefed)?;
        let records: Vec<String> = Lines::from(text.as_ref()).into_iter().collect();
        let briefed = records.iter().rev().find_map(|line| Briefed::read(line))?;
        let worktree = briefed.worktree?;
        let fixed = ground.scratchpad(session).into_iter().chain([PathBuf::from(Self::DEVICE)]);
        let roots = [worktree.clone()].into_iter().chain(briefed.shared).chain(fixed).collect();
        Some(Bounds { worktree, roots })
    }

    pub fn outside<'path>(&self, path: &'path Path) -> Option<&'path Path> {
        (!self.roots.iter().any(|root| path.starts_with(root))).then_some(path)
    }

    pub fn worktree(&self) -> &Path {
        &self.worktree
    }
}

impl Briefed {
    fn read(recorded: &str) -> Option<Briefed> {
        let record: Record = Json::read(recorded).ignoring(Ignored::Unbriefed)?;
        Briefed::told(record.message?.content.read()?)
    }

    pub fn told(body: &str) -> Option<Briefed> {
        let briefed =
            Lines::from(body).into_iter().fold(Briefed::default(), |briefed, line| match Bound::read(&line) {
                Some(Bound::Worktree(path)) => Briefed { worktree: Some(PathBuf::from(path)), ..briefed },
                Some(Bound::Shared(path)) => {
                    Briefed { shared: briefed.shared.into_iter().chain([PathBuf::from(path)]).collect(), ..briefed }
                }
                None => briefed,
            });
        briefed.worktree.is_some().then_some(briefed)
    }
}
