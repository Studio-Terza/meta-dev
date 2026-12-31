use file_ports::{Location, Root, Size};
use machine::{List, Make, Read, Tail};
use timer_ports::Timeout;
use transcript_ports::SessionId;

#[derive(Clone, Debug)]
pub struct Places {
    transcripts: Root,
    tasks: Option<Root>,
    meta: Root,
}

impl Places {
    const AGENTS: &'static str = "agents";
    const MEMORY: &'static str = "memory";
    const OUTPUT: &'static str = "output";
    const TASKS: &'static str = "tasks";
    const TRANSCRIPT: &'static str = "jsonl";
    const TREE: &'static str = "rulings.json";

    #[must_use]
    pub fn new(transcripts: Root, tasks: Option<Root>, meta: Root) -> Places {
        Places { transcripts, tasks, meta }
    }

    pub(crate) fn listing(&self) -> List {
        List::new(self.transcripts.clone())
    }

    pub(crate) fn transcript(&self, session: &SessionId) -> Read {
        Read::new(self.transcripts.joined(&Location::from(format!("{session}.{}", Places::TRANSCRIPT))))
    }

    pub(crate) fn output(&self, session: &SessionId, task: &Location, quiet: Timeout) -> Option<Tail> {
        let folder = Location::from(session.to_string()).join(Places::TASKS);
        let file = folder.join(format!("{}.{}", task.display(), Places::OUTPUT));
        self.tasks.as_ref().map(|tasks| Tail::new(tasks.joined(&file), Size::new(0), quiet))
    }

    pub(crate) fn scratch(&self) -> Location {
        self.meta.joined(&Location::from(Places::AGENTS))
    }

    pub(crate) fn tree(&self) -> Location {
        self.meta.joined(&Location::from(Places::TREE))
    }

    pub(crate) fn memory(&self) -> Location {
        self.transcripts.joined(&Location::from(Places::MEMORY))
    }

    pub(crate) fn made(&self) -> Vec<Make> {
        [self.scratch(), self.memory()].map(Make::new).into()
    }
}
