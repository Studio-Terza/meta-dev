mod boundary;

use std::ffi::OsStr;

use file_ports::{Naming, Renaming};
use machine::{File, List, Refusal};
use newtype::Wrapping;

use crate::cli::request::{Given, Place};
pub use boundary::{Halt, Output, Stopped, Task, Tasks, Watch};

#[derive(Debug)]
pub struct Harness;

#[derive(Debug)]
pub struct Outputs {
    pub listed: Vec<Output>,
    pub listing: Listing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Listing {
    Whole,
    Partial,
}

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
        tasks.into_iter().chain([subagents]).map(|folder| List(folder.file())).collect()
    }

    pub fn outputs(listed: Vec<Result<Vec<File>, Refusal>>) -> Outputs {
        let unlisted = listed.iter().any(|folder| matches!(folder, Err(refused) if *refused != Refusal::Missing));
        let files = listed.into_iter().flatten().flatten();
        let outputs = files.filter_map(|file| Output::listed(&Place::new(file.inner().clone()))).collect();
        let listing = if unlisted { Listing::Partial } else { Listing::Whole };
        Outputs { listed: outputs, listing }
    }
}
