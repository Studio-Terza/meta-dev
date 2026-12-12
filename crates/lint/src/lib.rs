mod cache;
mod ignored;
mod root;

use std::collections::BTreeMap;
use std::fmt;
use std::io;

use console_ports::Argument;
use file_ports::{Location, Text};
use invariants::Ignoring;
use json_ports::{Json, JsonFailure};
use machine::{Answerer, Driven, Edge, Ended, File, Make, Next, Played, Read, Refusal, State, Tape, Write, Written};
use newtype::Wrapping;
use syntax::gathering::Resolving;
use syntax::{Families, Gathering, Gold, Half, Judged, Scored, Shown, Sought};

use cache::{Cache, Compared, Recording};
pub use cache::{Cached, Drift};
use ignored::Ignored;
pub use root::Root;
pub use syntax::{Holding, Verdict};

#[derive(Debug)]
struct Judging {
    judged: Judged,
    compared: Vec<Compared>,
}

#[derive(Debug)]
pub enum Linted {
    Judged { judged: Judged, drifts: Vec<Drift> },
    Printed(Text),
    Refused(Text),
}

#[derive(Next, Debug)]
enum Begun {
    Ended(Ended<Linted>),
    Golding(Golding),
    Gathering(Resolving<Judge>),
}

#[derive(Next, Debug)]
enum Golded {
    Ended(Ended<Linted>),
    Gathering(Resolving<Score>),
}

#[derive(Edge, Debug)]
#[edge(on = Holding, to = Filing, lent = Judge::judged)]
struct Judge {
    lint: Lint,
    working: Root,
}

#[derive(Edge, Debug)]
#[edge(on = Holding, to = Ended<Linted>, lent = Score::scored)]
struct Score {
    half: Half,
    gold: Gold,
    checkouts: Root,
}

#[derive(State, Debug)]
#[state(Next = Golded, by = Lint::golding)]
struct Golding {
    #[asks]
    gold: Read,
    half: Half,
    checkouts: Root,
}

#[derive(State, Debug)]
#[state(Next = Ended<Linted>, by = Judge::filing)]
struct Filing {
    #[asks]
    made: Vec<Make>,
    #[asks]
    written: Vec<Write>,
    judged: Judged,
    drifts: Vec<Drift>,
    shown: Vec<Cached>,
}

#[derive(Clone, Debug)]
pub struct Lint {
    roots: Vec<Root>,
    shown: Shown,
    scoring: Option<Half>,
    recording: Recording,
}

impl Lint {
    const LINT: &'static str = "lint";
    const TIMINGS: &'static str = "--timings";
    const RECORD: &'static str = "--record-queries";
    const SMELLS: &'static str = "--smells";
    const SEALED: &'static str = "--smells=test";
    const CURRENT: &'static str = ".";
    const FAMILIES: &'static str = "--families";
    const PIPELINES_TUNE: &'static str = "--pipelines=tune";
    const PIPELINES_TEST: &'static str = "--pipelines=test";
    const PIPELINES_USAGE: &'static str = "usage: lint --pipelines=<tune|test> <gold.toml> <checkouts directory>";
    const UNANSWERED: &'static str = "the lint's reads and writes went unanswered";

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

    pub fn played<A: Answerer>(&self, working: Root, tape: Tape<A>) -> Played<Linted> {
        self.clone().begun(working).driven(tape)
    }

    fn begun(self, working: Root) -> Begun {
        match (self.scoring, self.roots.as_slice()) {
            (Some(half), [gold, checkouts]) => Begun::Golding(Golding {
                gold: Read(File::new(gold.inner().clone())),
                half,
                checkouts: checkouts.clone(),
            }),
            (Some(_half), _) => Begun::Ended(Ended(Linted::Refused(Text::new(Lint::PIPELINES_USAGE.to_owned())))),
            (None, _) => {
                let caches: Vec<Cache> = self.roots.iter().map(|root| Cache::new(&working, root)).collect();
                let sought = Sought {
                    trees: self.roots.iter().map(|root| root.inner().clone()).collect(),
                    folders: caches.iter().map(Cache::directory).collect(),
                    files: caches.iter().map(|cache| cache.schema().inner().clone()).collect(),
                };
                let at = working.inner().clone();
                Begun::Gathering(Gathering::begun(&at, sought, Judge { lint: self, working }))
            }
        }
    }

    pub fn told(&self, linted: Option<Linted>, out: &mut impl io::Write, err: &mut impl io::Write) -> Verdict {
        match linted {
            Some(Linted::Judged { judged, drifts }) => self.ruled(judged, &drifts, out, err),
            Some(Linted::Printed(text)) => match write!(out, "{}", text.read()) {
                Ok(()) => Verdict::Clean,
                Err(failure) => Lint::refused(failure, err),
            },
            Some(Linted::Refused(said)) => Lint::refused(said.read(), err),
            None => Lint::refused(Lint::UNANSWERED, err),
        }
    }

    fn refused(said: impl fmt::Display, err: &mut impl io::Write) -> Verdict {
        writeln!(err, "{said}").ignoring(Ignored::Unwritable);
        Verdict::Refused
    }

    pub fn verdict(
        &self,
        holding: &Holding,
        working: &Root,
        out: &mut impl io::Write,
        err: &mut impl io::Write,
    ) -> Verdict {
        let Judging { judged, compared } = self.compared(holding, working);
        let drifts: Vec<Drift> = compared.into_iter().flat_map(|held| held.drifts).collect();
        self.ruled(judged, &drifts, out, err)
    }

    fn compared(&self, holding: &Holding, working: &Root) -> Judging {
        let roots: Vec<Location> = self.roots.iter().map(|root| root.inner().clone()).collect();
        let judged = Judged::read(holding, working.inner(), &roots, self.shown);
        let caches = self.roots.iter().map(|root| Cache::new(working, root));
        let compared = caches.map(|cache| cache.compared(holding, &judged, self.recording)).collect();
        Judging { judged, compared }
    }

    fn ruled(&self, judged: Judged, drifts: &[Drift], out: &mut impl io::Write, err: &mut impl io::Write) -> Verdict {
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

impl Judge {
    fn judged(self, holding: &Holding) -> Filing {
        let Judge { lint, working } = self;
        let Judging { judged, compared } = lint.compared(holding, &working);
        let filed = compared.iter().flat_map(|held| held.filings.iter().map(move |filing| (filing, &held.cache)));
        let made = filed.clone().map(|(_filing, cache)| Make(File::new(cache.directory()))).collect();
        let written = filed.clone().map(|(filing, _cache)| filing.written()).collect();
        let shown = filed.map(|(filing, cache)| filing.shown(cache)).collect();
        let drifts = compared.into_iter().flat_map(|held| held.drifts).collect();
        Filing { made, written, judged, drifts, shown }
    }

    fn filing(
        state: Filing,
        makes: Vec<Result<Written, Refusal>>,
        writes: Vec<Result<Written, Refusal>>,
    ) -> Ended<Linted> {
        let Filing { judged, drifts, shown, .. } = state;
        let filed = shown.into_iter().zip(makes.into_iter().zip(writes));
        let unfiled =
            filed.map(|(path, (made, wrote))| made.and(wrote).map_err(|source| Drift::Unfiled { path, source }));
        let drifted = match unfiled.collect::<Result<Vec<Written>, Drift>>() {
            Ok(_filed) => Vec::new(),
            Err(drift) => vec![drift],
        };
        Ended(Linted::Judged { judged, drifts: drifts.into_iter().chain(drifted).collect() })
    }
}

impl Lint {
    fn golding(state: Golding, read: Result<Text, Refusal>) -> Golded {
        let Golding { half, checkouts, .. } = state;
        let mined = read.map_err(|refused| refused.to_string());
        match mined.and_then(|text| Gold::read(text.read()).map_err(|failure| failure.to_string())) {
            Ok(gold) => {
                let trees = gold
                    .commits(half)
                    .into_iter()
                    .map(|commit| checkouts.inner().join(commit).join(Lint::CURRENT))
                    .collect();
                let sought = Sought { trees, ..Sought::default() };
                Golded::Gathering(Gathering::begun(&Location::default(), sought, Score { half, gold, checkouts }))
            }
            Err(said) => Golded::Ended(Ended(Linted::Refused(Text::new(said)))),
        }
    }
}

impl Score {
    fn scored(self, holding: &Holding) -> Ended<Linted> {
        let Score { half, gold, checkouts } = self;
        let flagged: BTreeMap<&str, Families> = gold
            .commits(half)
            .into_iter()
            .map(|commit| {
                let working = checkouts.inner().join(commit);
                let roots = [Location::from(Lint::CURRENT)];
                (commit, Judged::read(holding, &working, &roots, Shown::Families).families())
            })
            .collect();
        let scored = gold.scored(half, &flagged);
        let tally = Scored::tally(&scored);
        let lines = scored.iter().map(|each| Json::Compact.written(each)).chain([Json::Compact.written(&tally)]);
        Ended(match lines.collect::<Result<Vec<String>, JsonFailure>>() {
            Ok(each) => Linted::Printed(Text::new(each.into_iter().flat_map(|line| [line, "\n".to_owned()]).collect())),
            Err(failure) => Linted::Refused(Text::new(failure.to_string())),
        })
    }
}
