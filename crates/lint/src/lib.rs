mod cache;
mod ignored;
mod queries;

use std::io::Write;

use console_ports::Argument;
use dispatch_ports::SystemShell;
use file_ports::{Disk, Location, Text};
use git_ports::Homed;
use invariants::Ignoring;
use logos::Logos;
use syntax::{Failure, Judged, Metadata, Uses};

use cache::Cache;
use ignored::Ignored;
use queries::Queries;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Clean,
    Refused,
}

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

    pub fn run(&self, err: &mut impl Write) -> Verdict {
        let homed = Homed::found(SystemShell::ran(&Homed::search(Location::from(Lint::CURRENT))));
        let judged = match self.judged() {
            Ok(judged) => judged.to_string(),
            Err(refusal) => format!("{refusal}\n"),
        };
        let leaked = homed.iter().flat_map(|home| [home.to_string(), "\n".to_owned()]);
        let said: String = [judged].into_iter().chain(leaked).collect();
        match (said.as_str(), write!(err, "{said}").ignoring(Ignored::Unwritable)) {
            ("", Some(())) => Verdict::Clean,
            _ => Verdict::Refused,
        }
    }

    fn judged(&self) -> Result<Text, Failure> {
        let metadata = Metadata::told(SystemShell::ran(&Metadata::asked(self.root.clone())))?;
        let sources = metadata.sources(&Disk)?;
        let uses = self.uses.as_ref().map(|path| Uses::read(&Disk, path)).transpose()?;
        let judged = Judged::of(&metadata, &sources, uses.as_ref())?;

        let drifts = Queries::asked(&sources).compared(&Cache::new(&self.root), &Disk);
        let left: String = drifts
            .into_iter()
            .filter_map(|drift| match self.recording {
                Recording::Checked => Some(drift),
                Recording::Recorded => drift.settled(&Disk),
            })
            .flat_map(|drift| [drift.to_string(), "\n".to_owned()])
            .collect();
        Ok(Text::new(format!("{judged}{left}")))
    }
}
