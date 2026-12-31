use file_ports::{Location, Root, Size};
use json_derive::Foreign;
use machine::{List, Make, Read, Tail};
use timer_ports::Timeout;
use toml_ports::Toml;
use transcript_ports::SessionId;

#[derive(Clone, Debug)]
pub struct Places {
    home: Root,
    transcripts: Root,
    tasks: Option<Root>,
    meta: Root,
}

#[derive(Foreign, Debug, serde::Deserialize)]
struct Configured {
    queue: Option<Location>,
}

impl Places {
    const AGENTS: &'static str = "agents";
    const LOCAL: &'static str = "local.toml";
    const MEMORY: &'static str = "memory";
    const OUTPUT: &'static str = "output";
    const TASKS: &'static str = "tasks";
    const TRANSCRIPT: &'static str = "jsonl";
    const TREE: &'static str = "rulings.json";

    #[must_use]
    pub fn new(home: Root, transcripts: Root, tasks: Option<Root>, meta: Root) -> Places {
        Places { home, transcripts, tasks, meta }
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

    pub(crate) fn local(&self) -> Read {
        Read::new(self.meta.joined(&Location::from(Places::LOCAL)))
    }

    pub(crate) fn queue(&self, local: &file_ports::Text) -> Option<Location> {
        let read = local.decoded::<Toml, Configured>();
        read.into_iter().find_map(|configured| configured.queue).map(|queue| self.home.joined(&queue))
    }
}
