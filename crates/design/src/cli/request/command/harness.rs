mod boundary;

use file_ports::{Location, Naming, Renaming, Text};
use invariants::Ignoring;
use machine::{File, List, Refusal};

use crate::cli::request::ignored::Ignored;
use crate::cli::request::{Given, Place, Spot};
pub use boundary::{Halt, Output, Patience, Stopped, Tasks};

#[derive(Debug)]
pub struct Harness;

impl Harness {
    pub fn folders(root: Option<&Place>, transcript: &Place) -> Vec<List> {
        let folded = |written: Location| {
            let stem = written.name(Naming::Stem);
            let slug = written.parent().and_then(|folder| folder.name(Naming::Whole));
            let tasks = root.zip(slug).zip(stem).map(|((harness, project), session)| {
                harness.joined(&Given::new(project.join(session))).joined(&Given::told(&Spot::Tasks))
            });
            let bare = Place::new(written.renamed(&Renaming::Extension(Text::default())));
            let subagents = bare.joined(&Given::told(&Spot::Subagents));
            tasks.into_iter().chain([subagents]).map(|folder| List(folder.file())).collect()
        };
        transcript.at(folded)
    }

    pub fn outputs(listed: Vec<Result<Vec<File>, Refusal>>) -> Vec<Output> {
        let files = listed.into_iter().flat_map(|folder| folder.ignoring(Ignored::Untasked).unwrap_or_default());
        files.filter_map(|file| file.at(|at| Output::listed(&Place::new(at)))).collect()
    }
}
