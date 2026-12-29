use std::collections::BTreeMap;
use std::process::ExitCode;
use std::time::Duration;

use console_ports::Answer;
use github_ports::{Annotation, Level, Message};
use grammar::Grammar;
use grammar::lines::Lines;
use json_derive::Foreign;
use json_ports::Json;
use machine::{Asking, Both, Ended, File, Parse, Request, State};
use machine_derive::Asking;
use pipeline::{Measure, Stepping, Verdict, Walk};

use crate::cone::{Crate, Metadata};
use crate::failure::Failure;
use crate::limits::{Limits, Seconds, Took};
use crate::named::StageName;
use crate::timed::Judged;

#[derive(Asking, Debug)]
pub(crate) struct Budgets {
    #[asks]
    limits: Parse<Limits>,
    #[asks]
    metadata: Parse<Metadata>,
    #[asks]
    timings: Parse<Timings>,
}

#[derive(Foreign, Debug)]
pub(crate) struct Timings(Vec<Unit>);

#[derive(Debug)]
struct Showing(Answer);

impl Stepping for Showing {
    type Item = Annotation;

    fn stepped(self, annotation: Annotation) -> Showing {
        Showing(self.0.showing(annotation))
    }
}

#[derive(Debug, serde::Deserialize)]
struct Unit {
    name: Crate,
    duration: Seconds,
}

#[derive(strum::IntoStaticStr, Clone, Copy, Debug)]
#[strum(serialize_all = "lowercase")]
pub(crate) enum Measured {
    Compile,
    Test,
}

impl Timings {
    const OPENING: &'static str = "const UNIT_DATA = [";
    const CLOSING: &'static str = "];";
}

impl Grammar for Timings {
    type Unread = Failure;

    fn parsed(text: &str) -> Result<Timings, Failure> {
        let data: Vec<String> = Lines::from(text)
            .into_iter()
            .skip_while(|line| line != Timings::OPENING)
            .skip(1)
            .take_while(|line| line != Timings::CLOSING)
            .collect();
        Json::read(&format!("[{}]", data.join("\n"))).map(Timings).map_err(Failure::Timings)
    }
}

impl State for Budgets {
    type Next = Ended<Result<Answer, Failure>>;

    fn next(self, read: <Self::Asks as Request>::Answer) -> Ended<Result<Answer, Failure>> {
        Ended(Budgets::budgeted(read))
    }
}

impl Budgets {
    pub(crate) fn new([limits, metadata, timings]: [File; 3]) -> Budgets {
        Budgets { limits: Parse::from(limits), metadata: Parse::from(metadata), timings: Parse::from(timings) }
    }

    fn budgeted(
        Both(limited, Both(metadata, timings)): <<Budgets as Asking>::Asks as Request>::Answer,
    ) -> Result<Answer, Failure> {
        let limits = limited?;
        let members = metadata?.members();
        let Timings(units) = timings?;
        let timed = units
            .into_iter()
            .filter(|unit| members.contains(&unit.name))
            .map(|unit| Ok((unit.name, unit.duration.spanned()?)))
            .collect::<Result<Vec<(Crate, Duration)>, Failure>>()?;
        let spent: BTreeMap<Crate, Duration> =
            BTreeMap::total(timed.into_iter().map(|(name, took)| BTreeMap::from([(name, took)])));
        Budgets::answered(&limits, Measured::Compile, spent, Vec::new())
    }

    pub(crate) fn answered(
        limits: &Limits,
        measured: Measured,
        spent: BTreeMap<Crate, Duration>,
        unfinished: Vec<Annotation>,
    ) -> Result<Answer, Failure> {
        let named: Vec<(StageName, Took)> =
            spent.into_iter().map(|(name, took)| (measured.stage(&name), Took::from(took))).collect();
        let judged = named.iter().map(|(stage, took)| {
            let within = limits.stage(&measured.within());
            match limits.stage(stage).or(within) {
                Some(limit) => {
                    let verdict = limit.judged(*took)?;
                    Ok((verdict, Judged::new(stage, limit, verdict, *took).annotation()))
                }
                None => Ok((
                    Verdict::Over,
                    Annotation::new(
                        Level::Error,
                        Message::new(format!("{stage}: the limits hold no budget for it, took {} s", took.seconds())),
                    ),
                )),
            }
        });
        let annotated = judged.collect::<Result<Vec<(Verdict, Annotation)>, Failure>>()?;
        let over = annotated.iter().any(|(verdict, _annotation)| *verdict == Verdict::Over);
        let code = if over || !unfinished.is_empty() { ExitCode::FAILURE } else { ExitCode::SUCCESS };
        let shown = unfinished.into_iter().chain(annotated.into_iter().map(|(_verdict, annotation)| annotation));
        Ok(Walk::stepped(Showing(Answer::new(code)), shown).0)
    }
}

impl Measured {
    const COMPILING: &'static str = "test-compile";
    const RUNNING: &'static str = "test-run";

    pub(crate) fn stage(self, name: &Crate) -> StageName {
        let measured: &'static str = self.into();
        StageName::new(format!("{measured} {name}"))
    }

    fn within(self) -> StageName {
        StageName::new(String::from(match self {
            Measured::Compile => Measured::COMPILING,
            Measured::Test => Measured::RUNNING,
        }))
    }
}
