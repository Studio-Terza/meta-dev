mod cache;
mod gathering;
mod ignored;
mod root;

use std::collections::BTreeMap;
use std::fmt;
use std::io::{self, Write};

use console_ports::Argument;
use file_ports::{Filed, Files, Location};
use invariants::Ignoring;
use json_ports::Json;
use syntax::{Families, Gold, Half, Judged, Scored, Shown};

use cache::{Cache, Compared, Drift, Recording};
use gathering::Gathering;
use ignored::Ignored;
pub use root::Root;
pub use syntax::{Holding, Verdict};

#[derive(strum::IntoStaticStr, strum::VariantArray, Clone, Copy, Debug, PartialEq, Eq)]
enum Verb {
    #[strum(serialize = "lint")]
    Lint,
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
    const TIMINGS: &'static str = "--timings";
    const RECORD: &'static str = "--record-queries";
    const SMELLS: &'static str = "--smells";
    const SEALED: &'static str = "--smells=test";
    const CURRENT: &'static str = ".";
    const FAMILIES: &'static str = "--families";
    const PIPELINES_TUNE: &'static str = "--pipelines=tune";
    const PIPELINES_TEST: &'static str = "--pipelines=test";
    const PIPELINES_USAGE: &'static str = "usage: lint --pipelines=<tune|test> <gold.toml> <checkouts directory>";

    #[must_use]
    pub fn asked(arguments: &[Argument]) -> Option<Lint> {
        match arguments {
            [first, rest @ ..] => first.named().map(|Verb::Lint| Lint::from_args(rest)),
            [] => None,
        }
    }

    #[must_use]
    pub fn from_args(given: &[Argument]) -> Lint {
        let flag = |argument: &Argument| match argument.text() {
            Some(Lint::TIMINGS) => Some(Shown::Timings),
            Some(Lint::SMELLS) => Some(Shown::Smells(Half::Tune)),
            Some(Lint::SEALED) => Some(Shown::Smells(Half::Test)),
            Some(Lint::FAMILIES) => Some(Shown::Families),
            Some(_) | None => None,
        };
        let scored = |argument: &Argument| match argument.text() {
            Some(Lint::PIPELINES_TUNE) => Some(Half::Tune),
            Some(Lint::PIPELINES_TEST) => Some(Half::Test),
            Some(_) | None => None,
        };
        let recorded = |argument: &Argument| (argument.text() == Some(Lint::RECORD)).then_some(Recording::Recorded);
        let shown = given.iter().find_map(flag).unwrap_or(Shown::Gate);
        let scoring = given.iter().find_map(scored);
        let recording = given.iter().find_map(recorded).unwrap_or(Recording::Checked);
        let named: Vec<Root> = given
            .iter()
            .filter(|argument| flag(argument).is_none() && recorded(argument).is_none() && scored(argument).is_none())
            .map(|argument| Root::new(argument.path()))
            .collect();
        let roots = match named.first() {
            Some(_) => named,
            None => vec![Root::new(Location::from(Lint::CURRENT))],
        };
        Lint { roots, shown, scoring, recording }
    }

    pub fn run(&self, files: &impl Files, working: &Root, out: &mut impl Write, err: &mut impl Write) -> Verdict {
        match (self.scoring, self.roots.as_slice()) {
            (Some(half), [gold, checkouts]) => Lint::pipelines(files, half, gold, checkouts, out, err),
            (Some(_half), _) => Lint::refused(Lint::PIPELINES_USAGE, err),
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
                self.ruled(judged, &drifts, out, err)
            }
        }
    }

    fn pipelines(
        files: &impl Files,
        half: Half,
        gold: &Root,
        checkouts: &Root,
        out: &mut impl Write,
        err: &mut impl Write,
    ) -> Verdict {
        let loaded = gold.at(|at| files.read_text(at)).map_err(|failure| failure.to_string());
        let read = loaded.and_then(|text| Gold::read(text.read()).map_err(|failure| failure.to_string()));
        match read {
            Ok(mined) => {
                let commits = mined.commits(half);
                let flagged: BTreeMap<&str, Families> = commits
                    .into_iter()
                    .map(|commit| {
                        let working = checkouts.at(|at| at.join(commit));
                        let roots = [Location::from(Lint::CURRENT)];
                        let judged = Gathering::read(files, &working, &roots, |holding| {
                            Judged::read(&holding, &working, &roots, Shown::Families)
                        });
                        judged.made(|families| (commit, families))
                    })
                    .collect();
                let scored = mined.scored(half, &flagged);
                let tally = Scored::tally(&scored);
                let written = scored
                    .iter()
                    .map(|each| Json::Compact.written(each))
                    .chain([Json::Compact.written(&tally)])
                    .map(|line| writeln!(out, "{}", line.map_err(io::Error::other)?))
                    .find(Result::is_err);
                match written {
                    Some(Err(failure)) => Lint::refused(failure, err),
                    Some(Ok(())) | None => Verdict::Clean,
                }
            }
            Err(failure) => Lint::refused(failure, err),
        }
    }

    fn refused(said: impl fmt::Display, err: &mut impl Write) -> Verdict {
        writeln!(err, "{said}").ignoring(Ignored::Unwritable);
        Verdict::Refused
    }

    #[must_use]
    pub fn gathered(&self, files: &impl Files, working: &Root) -> Holding {
        let roots: Vec<Location> = self.roots.iter().map(|root| root.at(Location::clone)).collect();
        let cached: Vec<Location> = self.roots.iter().flat_map(|root| Cache::new(working, root).named(files)).collect();
        let added = |holding: Holding| holding.added(Gathering::named(files, &cached));
        working.at(|at| Gathering::read(files, at, &roots, added))
    }

    pub fn verdict(&self, holding: &Holding, working: &Root, out: &mut impl Write, err: &mut impl Write) -> Verdict {
        let Judging { judged, compared } = self.compared(holding, working);
        let drifts: Vec<Drift> = compared.into_iter().flat_map(|held| held.drifts).collect();
        self.ruled(judged, &drifts, out, err)
    }

    fn compared<'run>(&self, holding: &Holding, working: &'run Root) -> Judging<'run> {
        let roots: Vec<Location> = self.roots.iter().map(|root| root.at(Location::clone)).collect();
        let judged = working.at(|at| Judged::read(holding, at, &roots, self.shown));
        let caches = self.roots.iter().map(|root| Cache::new(working, root));
        let compared = caches.map(|cache| cache.compared(holding, &judged, self.recording)).collect();
        Judging { judged, compared }
    }

    fn ruled(&self, judged: Judged, drifts: &[Drift], out: &mut impl Write, err: &mut impl Write) -> Verdict {
        let written = judged.written(self.shown, out, err).and_then(|verdict| {
            let drifted = drifts.iter().map(|drift| writeln!(err, "{drift}")).find(Result::is_err);
            drifted.transpose()?;
            Ok(match (verdict, drifts.first()) {
                (Verdict::Clean, Some(_drifted)) => Verdict::Violations,
                (decided, _) => decided,
            })
        });
        match written {
            Ok(verdict) => verdict,
            Err(failure) => {
                writeln!(err, "cannot write the output: {failure}").ignoring(Ignored::Unwritable);
                Verdict::Refused
            }
        }
    }
}
