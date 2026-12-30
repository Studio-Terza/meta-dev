mod cache;
mod gathering;
mod ignored;
mod queries;

use std::collections::BTreeMap;
use std::io::{self, Write};

use console_ports::Argument;
use dispatch_ports::Call;
use file_ports::{Bytes, FileFailure, Files, Location, Text};
use git_ports::Homed;
use invariants::Ignoring;
use logos::Logos;
use port_core::{Port, Serve};
use syntax::{Half, Holding, Judged, Shown};

use cache::{Cache, Drift};
use gathering::Gathering;
use ignored::Ignored;
use queries::Queries;
pub use syntax::Verdict;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Recording {
    Checked,
    Recorded,
}

#[derive(Logos, json_derive::Foreign, Clone, Copy, Debug, PartialEq, Eq)]
enum Word {
    #[token("lint")]
    Lint,
    #[token("--timings")]
    Timings,
    #[token("--record-queries")]
    Record,
    #[token("--smells")]
    Smells,
    #[token("--smells=test")]
    Sealed,
}

#[derive(Debug)]
struct Judging {
    judged: Judged,
    drifts: Vec<Drift>,
}

#[derive(Debug, Default)]
pub struct Gathered {
    holding: Holding,
    queries: Queries,
}

#[derive(Debug)]
pub struct Lint {
    roots: Vec<Location>,
    shown: Shown,
    recording: Recording,
}

impl From<BTreeMap<Location, Text>> for Gathered {
    fn from(texts: BTreeMap<Location, Text>) -> Gathered {
        Gathered::default().added(texts.into_iter().map(|(path, text)| (path, Ok(text))).collect())
    }
}

impl From<BTreeMap<Location, Bytes>> for Gathered {
    fn from(held: BTreeMap<Location, Bytes>) -> Gathered {
        let undecoded = |_undecoded| FileFailure::from(io::Error::from(io::ErrorKind::InvalidData));
        Gathered::default()
            .added(held.into_iter().map(|(path, bytes)| (path, bytes.text().map_err(undecoded))).collect())
    }
}

impl Gathered {
    fn added(self, read: BTreeMap<Location, Result<Text, FileFailure>>) -> Gathered {
        Gathered { queries: self.queries.added(&read), holding: self.holding.added(read) }
    }
}

impl Lint {
    const CURRENT: &'static str = ".";

    #[must_use]
    pub fn asked(arguments: &[Argument]) -> Option<Lint> {
        match arguments {
            [first, rest @ ..] if first.word() == Some(Word::Lint) => Some(Lint::from_args(rest)),
            [..] => None,
        }
    }

    #[must_use]
    pub fn from_args(given: &[Argument]) -> Lint {
        let words: Vec<Option<Word>> = given.iter().map(Argument::word).collect();
        let asked = words.iter().find_map(|word| match word {
            Some(Word::Timings) => Some(Shown::Timings),
            Some(Word::Smells) => Some(Shown::Smells(Half::Tune)),
            Some(Word::Sealed) => Some(Shown::Smells(Half::Test)),
            Some(Word::Lint | Word::Record) | None => None,
        });
        let shown = asked.unwrap_or(Shown::Gate);
        let recording = if words.contains(&Some(Word::Record)) { Recording::Recorded } else { Recording::Checked };
        let named: Vec<Location> = given
            .iter()
            .zip(words)
            .filter(|(_argument, word)| matches!(word, Some(Word::Lint) | None))
            .map(|(argument, _word)| Location::from(argument))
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

    fn gathered(&self, files: &impl Files, working: &Location) -> Gathered {
        let cached: Vec<Location> = self.roots.iter().flat_map(|root| Cache::new(working, root).named(files)).collect();
        Gathering::read(files, working, &self.roots).added(Gathering::named(files, &cached))
    }

    pub fn verdict(
        &self,
        gathered: &Gathered,
        working: &Location,
        out: &mut impl Write,
        err: &mut impl Write,
    ) -> Verdict {
        let Judging { judged, drifts } = self.compared(gathered, working);
        self.ruled(judged, &drifts, out, err)
    }

    fn compared(&self, gathered: &Gathered, working: &Location) -> Judging {
        let judged = Judged::read(&gathered.holding, working, &self.roots, self.shown);
        let caches = self.roots.iter().map(|root| Cache::new(working, root));
        let drifts = caches.flat_map(|cache| gathered.queries.compared(&cache)).collect();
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
