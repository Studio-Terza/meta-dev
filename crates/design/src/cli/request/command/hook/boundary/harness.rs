mod boundary;

use std::ffi::OsStr;

use file_ports::{Files, Kind, Location, Naming, Renaming};
use invariants::Ignoring;
use newtype::Wrapping;
use timer_ports::Wall;

use crate::cli::request::ignored::Ignored;
use crate::cli::request::{Given, Place};
pub use boundary::{Halt, Stopped, Tasks};
use boundary::{Output, Task};

#[derive(Debug)]
pub struct Harness<'files, F: Files> {
    files: &'files F,
    root: Option<&'files Place>,
    now: Wall,
}

impl<'files, F: Files> Harness<'files, F> {
    const TASKS: &'static str = "tasks";
    const SUBAGENTS: &'static str = "subagents";

    pub fn new(files: &'files F, root: Option<&'files Place>, now: Wall) -> Harness<'files, F> {
        Harness { files, root, now }
    }

    pub fn tasks(&self, transcript: &Place) -> Tasks {
        let listed: Vec<Location> = self
            .folders(transcript)
            .iter()
            .flat_map(|folder| self.files.entries(folder.inner()).ignoring(Ignored::Untasked).unwrap_or_default())
            .collect();
        listed
            .iter()
            .filter_map(|path| Output::listed(&Place::new(path.clone())))
            .filter_map(|output| {
                let written = output.place().inner();
                let skipped = output.skipped(self.files.size(written).ignoring(Ignored::Untasked)?);
                let read = self.files.read_from(written, skipped.into_inner()).ignoring(Ignored::Untasked)?;
                let stamped = self.files.stamps(written).ignoring(Ignored::Untasked)?;
                Task::new(output, &read, stamped, self.now)
            })
            .collect()
    }

    fn folders(&self, transcript: &Place) -> Vec<Place> {
        let written = transcript.inner();
        let stem = written.name(Naming::Stem);
        let parent = written.parent();
        let slug = parent.as_ref().and_then(|folder| folder.name(Naming::Whole));
        let tasks = self.root.zip(slug).zip(stem).map(|((root, project), session)| {
            root.joined(&Given::new([project, session, OsStr::new(Self::TASKS)].iter().collect()))
        });
        let subagents = Place::new(written.renamed(Renaming::Extension("")).join(Self::SUBAGENTS));
        tasks
            .into_iter()
            .chain([subagents])
            .filter(|folder| self.files.kind(folder.inner()) == Kind::Directory)
            .collect()
    }
}
