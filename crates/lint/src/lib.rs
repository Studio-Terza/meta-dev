mod cache;
mod failure;
mod queries;

use console_ports::{Answer, Argument, Code};
use dispatch_ports::SystemShell;
use file_ports::{Disk, Location};
use git_ports::Homed;
use logos::Logos;
use syntax::{Judged, Metadata, Uses};

use cache::Cache;
pub use failure::Failure;
use queries::Queries;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Recording {
    Checked,
    Recorded,
}

#[derive(Logos, json_derive::Foreign, Clone, Copy, Debug, PartialEq, Eq)]
enum Word {
    #[token("lint")]
    Lint,
    #[token("--record-queries")]
    Record,
}

#[derive(Debug)]
pub struct Lint {
    root: Location,
    uses: Option<Location>,
    recording: Recording,
}

impl Lint {
    const CURRENT: &'static str = ".";

    #[must_use]
    pub fn asked(arguments: &[Argument]) -> Option<Lint> {
        let (_lint, rest) = arguments.split_first().filter(|(first, _)| first.word() == Some(Word::Lint))?;
        let (recorded, named): (Vec<&Argument>, Vec<&Argument>) =
            rest.iter().partition(|argument| argument.word() == Some(Word::Record));
        let recording = recorded.first().map_or(Recording::Checked, |_word| Recording::Recorded);
        let root = named.first().map_or(Location::from(Lint::CURRENT), |root| Location::from(*root));
        let uses = named.get(1).map(|uses| Location::from(*uses));
        Some(Lint { root, uses, recording })
    }

    pub fn run(&self) -> Result<Answer, Failure> {
        let metadata = Metadata::told(SystemShell::ran(&Metadata::asked(self.root.clone()))?)?;
        let files = metadata.files(&Disk)?;
        let uses = self.uses.as_ref().map(|path| Uses::read(&Disk, path)).transpose()?;
        let judged = Judged::of(&metadata, &files, uses.as_ref());
        let drifts = Queries::asked(&files).compared(&Cache::new(&self.root), &Disk)?;
        let left = drifts.into_iter().filter_map(|drift| match self.recording {
            Recording::Checked => Some(Ok(drift)),
            Recording::Recorded => drift.settled(&Disk).transpose(),
        });
        let drifted = left.map(|drift| Ok(drift?.to_string())).collect::<Result<String, Failure>>()?;
        let homed = Homed::found(SystemShell::ran(&Homed::search(Location::from(Lint::CURRENT)))?)?;
        let leaked: String = homed.iter().flat_map(|home| [home.to_string(), String::from("\n")]).collect();
        let said = format!("{judged}{drifted}{leaked}");
        Ok(if said.is_empty() { Answer::new(Code::Passed) } else { Answer::complained(said) })
    }
}
