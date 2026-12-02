mod cache;
mod ignored;
mod root;

use std::io::{self, Write};

use console_ports::Argument;
use file_ports::{Files, Location};
use invariants::Ignoring;
use json_ports::Json;
use newtype::Wrapping;
use syntax::{GoldenTest, Half, Judged, Shown};

use cache::{Cache, Drift, Recording};
use ignored::Ignored;
pub use root::Root;
pub use syntax::Verdict;

#[derive(Debug)]
pub struct Lint {
    roots: Vec<Root>,
    shown: Shown,
    recording: Recording,
    listing: Listing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Listing {
    Findings,
    Goldens,
}

#[derive(derive::Ours, Debug, serde::Serialize)]
struct Golden {
    package: Named,
    binary: Named,
    name: Named,
}

#[derive(newtype::Newtype, newtype::Serialize, Debug)]
struct Named(String);

impl From<&GoldenTest> for Golden {
    fn from(test: &GoldenTest) -> Golden {
        Golden {
            package: Named(test.package.clone()),
            binary: Named(test.binary.clone()),
            name: Named(test.name.clone()),
        }
    }
}

impl Lint {
    const LINT: &'static str = "lint";
    const TIMINGS: &'static str = "--timings";
    const RECORD: &'static str = "--record-queries";
    const GOLDENS: &'static str = "--goldens";
    const SMELLS: &'static str = "--smells";
    const SEALED: &'static str = "--smells=test";
    const CURRENT: &'static str = ".";

    #[must_use]
    pub fn asked(arguments: &[Argument]) -> Option<Lint> {
        match arguments {
            [first, rest @ ..] if first == Lint::LINT => Some(Lint::from_args(rest)),
            [..] => None,
        }
    }

    #[must_use]
    pub fn from_args(given: &[Argument]) -> Lint {
        let flag = |argument: &Argument| match argument.text() {
            Some(Lint::TIMINGS) => Some(Shown::Timings),
            Some(Lint::SMELLS) => Some(Shown::Smells(Half::Tune)),
            Some(Lint::SEALED) => Some(Shown::Smells(Half::Test)),
            Some(_) | None => None,
        };
        let recorded = |argument: &Argument| (argument.text() == Some(Lint::RECORD)).then_some(Recording::Recorded);
        let listed = |argument: &Argument| (argument.text() == Some(Lint::GOLDENS)).then_some(Listing::Goldens);
        let shown = given.iter().find_map(flag).unwrap_or(Shown::Gate);
        let recording = given.iter().find_map(recorded).unwrap_or(Recording::Checked);
        let listing = given.iter().find_map(listed).unwrap_or(Listing::Findings);
        let named: Vec<Root> = given
            .iter()
            .filter(|argument| flag(argument).is_none() && recorded(argument).is_none() && listed(argument).is_none())
            .map(|argument| Root::new(argument.path()))
            .collect();
        let roots = match named.first() {
            Some(_) => named,
            None => vec![Root::new(Location::from(Lint::CURRENT))],
        };
        Lint { roots, shown, recording, listing }
    }

    pub fn verdict(
        &self,
        files: &(impl Files + Sync),
        working: &Root,
        out: &mut impl Write,
        err: &mut impl Write,
    ) -> Verdict {
        let roots: Vec<Location> = self.roots.iter().map(|root| root.inner().clone()).collect();
        let judged = Judged::read(files, working.inner(), &roots, self.shown);
        let drifts: Vec<Drift> = self
            .roots
            .iter()
            .flat_map(|root| Cache::new(files, working, root).drifts(&judged, self.recording))
            .collect();
        let listed = match self.listing {
            Listing::Goldens => {
                let goldens: Vec<Golden> = judged.goldens().iter().map(Golden::from).collect();
                Some(Json::Pretty.written(&goldens).map_err(io::Error::other))
            }
            Listing::Findings => None,
        };
        let judging = match listed {
            Some(goldens) => goldens
                .and_then(|json| writeln!(out, "{json}"))
                .and_then(|()| judged.written(self.shown, &mut io::sink(), err)),
            None => judged.written(self.shown, out, err),
        };
        let written = judging.and_then(|verdict| {
            drifts.iter().try_for_each(|drift| writeln!(err, "{drift}"))?;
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
