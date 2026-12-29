mod boundary;

use std::ffi::OsStr;

use file_ports::{Location, Naming, Renaming, Root};
use machine::List;

pub use boundary::{Aging, Halt, Outputs, Stopped, Tasks};

#[derive(Debug)]
pub struct Harness;

impl Harness {
    const TASKS: &'static str = "tasks";
    const SUBAGENTS: &'static str = "subagents";

    pub fn folders(root: Option<&Root>, transcript: &Location) -> Vec<List> {
        let stem = transcript.name(Naming::Stem);
        let parent = transcript.parent();
        let slug = parent.as_ref().and_then(|folder| folder.name(Naming::Whole));
        let tasks = root.zip(slug).zip(stem).map(|((harness, project), session)| {
            harness.below(&[project, session, OsStr::new(Self::TASKS)].iter().collect())
        });
        let subagents = Root::from(transcript.renamed(Renaming::Extension("")).join(Self::SUBAGENTS));
        tasks.into_iter().chain([subagents]).map(List::new).collect()
    }
}
