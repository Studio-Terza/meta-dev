mod cache;
mod failure;
mod gathering;
mod ignored;
mod judged;
mod root;
mod spent;

use std::collections::BTreeMap;

use console_ports::{Argument, Told};
use detectors::{Families, Gold, Half, Scored};
use file_ports::{FileFailure, Filed, Files, Location, Part, Text};
use json_ports::{Json, JsonFailure};
use pipeline::Measure;
use toml_ports::Unread;
use workspace::Holding;

use cache::{Cache, Compared, Drift, Recording};
use gathering::Gathering;
pub use judged::{Judged, Shown};
pub use root::Root;
pub use spent::Stage;

#[derive(strum::EnumString, Clone, Copy, Debug, PartialEq, Eq)]
enum Verb {
    #[strum(serialize = "lint")]
    Lint,
}

#[derive(strum::EnumString, Clone, Copy, Debug, PartialEq, Eq)]
enum Flag {
    #[strum(serialize = "--timings")]
    Timings,
    #[strum(serialize = "--record-queries")]
    Record,
    #[strum(serialize = "--smells")]
    Smells,
    #[strum(serialize = "--smells=test")]
    Sealed,
    #[strum(serialize = "--families")]
    Families,
    #[strum(serialize = "--pipelines=tune")]
    PipelinesTune,
    #[strum(serialize = "--pipelines=test")]
    PipelinesTest,
}

#[derive(Debug, thiserror::Error)]
pub enum Unlinted {
    #[error("usage: lint --pipelines=<tune|test> <gold.toml> <checkouts directory>")]
    Unscored,
    #[error(transparent)]
    Unloaded(#[from] FileFailure),
    #[error(transparent)]
    Unread(#[from] Unread),
    #[error("cannot write the output: {0}")]
    Unwritten(#[from] JsonFailure),
}

#[derive(Debug)]
struct Judging<'run> {
    judged: Judged,
    compared: Vec<Compared<'run>>,
}

#[derive(Debug)]
pub struct Lint {
    roots: Vec<Root>,
    shown: Shown,
    scoring: Option<Half>,
    recording: Recording,
}

impl Lint {
    #[must_use]
    pub fn asked(arguments: &[Argument]) -> Option<Lint> {
        match arguments {
            [first, rest @ ..] => first.named().map(|Verb::Lint| Lint::from_args(rest)),
            [] => None,
        }
    }

    #[must_use]
    pub fn from_args(given: &[Argument]) -> Lint {
        let flags: Vec<Flag> = given.iter().filter_map(Argument::named).collect();
        let shown = flags.iter().find_map(|flag| match flag {
            Flag::Timings => Some(Shown::Timings),
            Flag::Smells => Some(Shown::Smells(Half::Tune)),
            Flag::Sealed => Some(Shown::Smells(Half::Test)),
            Flag::Families => Some(Shown::Families),
            Flag::Record | Flag::PipelinesTune | Flag::PipelinesTest => None,
        });
        let scoring = flags.iter().find_map(|flag| match flag {
            Flag::PipelinesTune => Some(Half::Tune),
            Flag::PipelinesTest => Some(Half::Test),
            Flag::Timings | Flag::Record | Flag::Smells | Flag::Sealed | Flag::Families => None,
        });
        let recording = if flags.contains(&Flag::Record) { Recording::Recorded } else { Recording::Checked };
        let named: Vec<Root> = given
            .iter()
            .filter(|argument| argument.named::<Flag>().is_none())
            .map(|argument| Root::new(Location::from(argument)))
            .collect();
        let roots = match named.first() {
            Some(_) => named,
            None => vec![Root::new(Location::from(Part::Current))],
        };
        Lint { roots, shown: shown.unwrap_or(Shown::Gate), scoring, recording }
    }

    pub fn run(&self, files: &impl Files, working: &Root) -> Result<Told, Unlinted> {
        match (self.scoring, self.roots.as_slice()) {
            (Some(half), [gold, checkouts]) => {
                let below = |root: &Root| root.at(|named| working.at(|at| at.join(named)));
                Lint::pipelines(files, half, &below(gold), &below(checkouts))
            }
            (Some(_half), _) => Err(Unlinted::Unscored),
            (None, _) => {
                let holding = self.gathered(files, working);
                let Judging { judged, compared } = self.compared(&holding, working);
                let writes =
                    compared.iter().flat_map(|held| held.filings.iter().map(|filing| filing.filed(files, &held.cache)));
                let unfiled = match writes.collect::<Result<Vec<Filed>, Drift>>() {
                    Ok(_filed) => Vec::new(),
                    Err(drift) => vec![drift],
                };
                let drifts: Vec<Drift> = compared.into_iter().flat_map(|held| held.drifts).chain(unfiled).collect();
                self.ruled(judged, &drifts)
            }
        }
    }

    fn pipelines(files: &impl Files, half: Half, gold: &Location, checkouts: &Location) -> Result<Told, Unlinted> {
        let mined = Gold::read(&files.read_text(gold)?)?;
        let judged = mined.commits(half).into_iter().map(|commit| {
            let working = checkouts.join(commit);
            let roots = [Location::from(Part::Current)];
            let judged = Gathering::read(files, &working, &roots, |holding| {
                Judged::read(&holding, &working, &roots, Shown::Families)
            });
            judged.made(|families| (commit, families))
        });
        let flagged: BTreeMap<&Text, Families> = judged.collect();
        let scored = mined.scored(half, &flagged);
        let tally = Json::Compact.written(&Scored::tally(&scored));
        let written = scored.iter().map(|each| Json::Compact.written(each)).chain([tally]);
        Ok(Told { shown: written.collect::<Result<Vec<Text>, JsonFailure>>()?, complaints: Vec::new() })
    }

    #[must_use]
    pub fn gathered(&self, files: &impl Files, working: &Root) -> Holding {
        let roots: Vec<Location> = self.roots.iter().map(|root| root.at(Location::clone)).collect();
        let cached: Vec<Location> = self.roots.iter().flat_map(|root| Cache::new(working, root).named(files)).collect();
        let added = |holding: Holding| holding.added(Gathering::named(files, &cached));
        working.at(|at| Gathering::read(files, at, &roots, added))
    }

    pub fn told(&self, holding: &Holding, working: &Root) -> Result<Told, Unlinted> {
        let Judging { judged, compared } = self.compared(holding, working);
        let drifts: Vec<Drift> = compared.into_iter().flat_map(|held| held.drifts).collect();
        self.ruled(judged, &drifts)
    }

    fn compared<'run>(&self, holding: &Holding, working: &'run Root) -> Judging<'run> {
        let roots: Vec<Location> = self.roots.iter().map(|root| root.at(Location::clone)).collect();
        let judged = working.at(|at| Judged::read(holding, at, &roots, self.shown));
        let caches = self.roots.iter().map(|root| Cache::new(working, root));
        let compared = caches.map(|cache| cache.compared(holding, &judged, self.recording)).collect();
        Judging { judged, compared }
    }

    fn ruled(&self, judged: Judged, drifts: &[Drift]) -> Result<Told, Unlinted> {
        let drifted = Told { complaints: drifts.iter().map(Text::told).collect(), ..Told::default() };
        Ok(judged.told(self.shown)?.joined(drifted))
    }
}
