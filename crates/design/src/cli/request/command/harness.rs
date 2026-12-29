mod boundary;

use std::ffi::OsStr;

use file_ports::{Naming, Renaming};
use invariants::Ignoring;
use machine::{File, List, Refusal};
use newtype::{Newtype, Wrapping};

use crate::cli::request::ignored::Ignored;
use crate::cli::request::{Given, Place};
pub use boundary::{Aging, Halt, Output, Stopped, Task, Tasks};

#[derive(Debug)]
pub struct Harness;

impl Harness {
    const TASKS: &'static str = "tasks";
    const SUBAGENTS: &'static str = "subagents";

    pub fn folders(root: Option<&Place>, transcript: &Place) -> Vec<List> {
        let written = transcript.inner();
        let stem = written.name(Naming::Stem);
        let parent = written.parent();
        let slug = parent.as_ref().and_then(|folder| folder.name(Naming::Whole));
        let tasks = root.zip(slug).zip(stem).map(|((harness, project), session)| {
            harness.joined(&Given::new([project, session, OsStr::new(Self::TASKS)].iter().collect()))
        });
        let subagents = Place::new(written.renamed(Renaming::Extension("")).join(Self::SUBAGENTS));
        tasks.into_iter().chain([subagents]).map(|folder| List::new(folder.file())).collect()
    }

    pub fn outputs(listed: Vec<Result<Vec<File>, Refusal>>) -> Vec<Output> {
        let files = listed.into_iter().flat_map(|folder| folder.ignoring(Ignored::Untasked).unwrap_or_default());
        files.filter_map(|file| Output::listed(&Place::new(file.inner().clone()))).collect()
    }
}
