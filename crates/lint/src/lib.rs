mod cache;
mod gathering;
mod ignored;

use std::io::Write;

use console_ports::Argument;
use dispatch_ports::Call;
use file_ports::{Files, Location};
use git_ports::Homed;
use invariants::Ignoring;
use port_core::{Port, Serve};
use syntax::{Half, Judged, Shown};

use cache::{Cache, Drift};
use gathering::Gathering;
use ignored::Ignored;
pub use syntax::{Holding, Verdict};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Recording {
    Checked,
    Recorded,
}

#[derive(Debug)]
struct Judging {
    judged: Judged,
    drifts: Vec<Drift>,
}

#[derive(Debug)]
pub struct Lint {
    roots: Vec<Location>,
    shown: Shown,
    recording: Recording,
}

impl Lint {
    const LINT: &'static str = "lint";
    const TIMINGS: &'static str = "--timings";
    const RECORD: &'static str = "--record-queries";
    const SMELLS: &'static str = "--smells";
    const SEALED: &'static str = "--smells=test";
    const CURRENT: &'static str = ".";

    #[must_use]
    pub fn asked(arguments: &[Argument]) -> Option<Lint> {
        match arguments {
            [first, rest @ ..] if first.as_os_str() == Lint::LINT => Some(Lint::from_args(rest)),
            [..] => None,
        }
    }

    #[must_use]
    pub fn from_args(given: &[Argument]) -> Lint {
        let flag = |argument: &Argument| match argument.as_os_str().to_str() {
            Some(Lint::TIMINGS) => Some(Shown::Timings),
            Some(Lint::SMELLS) => Some(Shown::Smells(Half::Tune)),
            Some(Lint::SEALED) => Some(Shown::Smells(Half::Test)),
            Some(_) | None => None,
        };
        let recorded = |argument: &Argument| (argument.as_os_str() == Lint::RECORD).then_some(Recording::Recorded);
        let shown = given.iter().find_map(flag).unwrap_or(Shown::Gate);
        let recording = given.iter().find_map(recorded).unwrap_or(Recording::Checked);
        let named: Vec<Location> = given
            .iter()
            .filter(|argument| flag(argument).is_none() && recorded(argument).is_none())
            .map(|argument| Location::new(argument.as_os_str()))
            .collect();
        let roots = match named.first() {
            Some(_) => named,
            None => vec![Location::from(Lint::CURRENT)],
        };
        Lint { roots, shown, recording }
    }

    pub fn run(
        &self,
        files: &impl Files,
        shell: &Port<'_, impl Serve<Call>>,
        out: &mut impl Write,
        err: &mut impl Write,
    ) -> Verdict {
        let working = Location::default();
        let homed = Homed::found(shell.ask(Homed::search(Location::from(Lint::CURRENT))));
        let Judging { judged, drifts } = self.compared(&self.gathered(files, &working), &working);
        let settled: Vec<Drift> = match self.recording {
            Recording::Checked => drifts,
            Recording::Recorded => {
                let unsettled = |drift: Drift| {
                    let Err(left) = drift.settled(files) else { return None };
                    Some(left)
                };
                drifts.into_iter().filter_map(unsettled).collect()
            }
        };
        let left: Vec<Drift> = settled.into_iter().chain(homed.into_iter().map(Drift::Homed)).collect();
        self.ruled(judged, &left, out, err)
    }

    #[must_use]
    pub fn gathered(&self, files: &impl Files, working: &Location) -> Holding {
        let cached: Vec<Location> = self.roots.iter().flat_map(|root| Cache::new(working, root).named(files)).collect();
        Gathering::read(files, working, &self.roots).added(Gathering::named(files, &cached))
    }

    pub fn verdict(
        &self,
        holding: &Holding,
        working: &Location,
        out: &mut impl Write,
        err: &mut impl Write,
    ) -> Verdict {
        let Judging { judged, drifts } = self.compared(holding, working);
        self.ruled(judged, &drifts, out, err)
    }

    fn compared(&self, holding: &Holding, working: &Location) -> Judging {
        let judged = Judged::read(holding, working, &self.roots, self.shown);
        let caches = self.roots.iter().map(|root| Cache::new(working, root));
        let drifts = caches.flat_map(|cache| cache.compared(holding, &judged)).collect();
        Judging { judged, drifts }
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
