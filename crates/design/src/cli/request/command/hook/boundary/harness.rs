mod boundary;

use std::ffi::OsStr;
use std::path::Path;

use invariants::Ignoring;
use machine::{File, List, Refusal};
use newtype::Wrapping;

use crate::cli::request::ignored::Ignored;
use crate::cli::request::{Given, Place};
pub use boundary::{Halt, Output, Stopped, Task, Tasks};

#[derive(Debug)]
pub struct Harness;

impl Harness {
    const TASKS: &'static str = "tasks";
    const SUBAGENTS: &'static str = "subagents";

    pub fn folders(root: Option<&Place>, transcript: &Place) -> Vec<List> {
        let written = transcript.inner();
        let stem = written.file_stem();
        let slug = written.parent().and_then(Path::file_name);
        let tasks = root.zip(slug).zip(stem).map(|((harness, project), session)| {
            harness.joined(&Given::new([project, session, OsStr::new(Self::TASKS)].iter().collect()))
        });
        let subagents = Place::new(written.with_extension("").join(Self::SUBAGENTS));
        tasks.into_iter().chain([subagents]).map(|folder| List(folder.file())).collect()
    }

    pub fn outputs(listed: Vec<Result<Vec<File>, Refusal>>) -> Vec<Output> {
        let files = listed.into_iter().flat_map(|folder| folder.ignoring(Ignored::Untasked).unwrap_or_default());
        files.filter_map(|file| Output::listed(&Place::new(file.into_inner()))).collect()
    }
}
