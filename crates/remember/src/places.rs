use std::fmt;

use claude_ports::{Model, Prompt};
use file_ports::{Location, Text};
use json_ports::{Decode, Shaped};
use machine::{Idle, List, Make, Read, Write};
use transcript_ports::SessionId;

use crate::index::{Front, Index};

#[derive(Clone, Debug)]
pub struct Places {
    transcripts: Location,
    tasks: Option<Location>,
    meta: Location,
}

impl Places {
    const AGENTS: &'static str = "agents";
    const MARKDOWN: &'static str = "md";
    const MEMORY: &'static str = "memory";
    const OUTPUT: &'static str = "output";
    const TASKS: &'static str = "tasks";
    const TRANSCRIPT: &'static str = "jsonl";
    const TREE: &'static str = "rulings.json";

    #[must_use]
    pub fn new(transcripts: Location, tasks: Option<Location>, meta: Location) -> Places {
        Places { transcripts, tasks, meta }
    }

    pub(crate) fn listing(&self) -> List<transcript_ports::Read> {
        List::new(self.transcripts.clone(), Location::from(Places::TRANSCRIPT))
    }

    pub(crate) fn transcript(&self, session: &SessionId) -> Read {
        Read::new(self.transcripts.join(format!("{session}.{}", Places::TRANSCRIPT)))
    }

    pub(crate) fn output(&self, session: &SessionId, task: &Location) -> Option<Idle> {
        let file = format!("{}.{}", task.display(), Places::OUTPUT);
        self.tasks.as_ref().map(|tasks| Idle::new(tasks.join(session.to_string()).join(Places::TASKS).join(file)))
    }

    pub(crate) fn asking<Item: Decode + Shaped>(&self, said: &impl fmt::Display, model: Model) -> Prompt<Item> {
        Prompt::new(said, model, &self.meta.join(Places::AGENTS))
    }

    pub(crate) fn tree(&self) -> Read {
        Read::new(self.meta.join(Places::TREE))
    }

    pub(crate) fn grown(&self, tree: Text) -> Write {
        Write::new(self.meta.join(Places::TREE), tree)
    }

    pub(crate) fn memories(&self) -> List<Front> {
        List::new(self.transcripts.join(Places::MEMORY), Location::from(Places::MARKDOWN))
    }

    pub(crate) fn indexed(&self, index: Text) -> Write {
        Write::new(self.transcripts.join(Places::MEMORY).join(Index::FILE), index)
    }

    pub(crate) fn made(&self) -> Vec<Make> {
        [self.meta.join(Places::AGENTS), self.transcripts.join(Places::MEMORY)].map(Make::new).into()
    }
}
