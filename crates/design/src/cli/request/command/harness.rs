mod boundary;

use std::ffi::OsStr;

use file_ports::{Location, Naming, Renaming};
use invariants::Ignoring;
use machine::{File, List, Refusal};

use crate::cli::request::ignored::Ignored;
use crate::cli::request::{Given, Place};
pub use boundary::{Halt, Output, Stopped, Task, Tasks, Watch};

#[derive(Debug)]
pub struct Harness;

impl Harness {
    const TASKS: &'static str = "tasks";
    const SUBAGENTS: &'static str = "subagents";

    pub fn folders(root: Option<&Place>, transcript: &Place) -> Vec<List> {
        let folded = |written: Location| {
            let stem = written.name(Naming::Stem).map(OsStr::to_os_string);
            let parent = written.parent();
            let slug = parent.as_ref().and_then(|folder| folder.name(Naming::Whole).map(OsStr::to_os_string));
            let tasks = root.zip(slug).zip(stem).map(|((harness, project), session)| {
                let within = [project.as_os_str(), session.as_os_str(), OsStr::new(Self::TASKS)].iter().collect();
                harness.joined(&Given::new(within))
            });
            let subagents = Place::new(written.renamed(Renaming::Extension("")).join(Self::SUBAGENTS));
            tasks.into_iter().chain([subagents]).map(|folder| List(folder.file())).collect()
        };
        transcript.at(folded)
    }

    pub fn outputs(listed: Vec<Result<Vec<File>, Refusal>>) -> Vec<Output> {
        let files = listed.into_iter().flat_map(|folder| folder.ignoring(Ignored::Untasked).unwrap_or_default());
        files.filter_map(|file| file.at(|at| Output::listed(&Place::new(at)))).collect()
    }
}
