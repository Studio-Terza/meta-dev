use std::collections::BTreeMap;
use std::str::FromStr;

use console_ports::{Answer, Argument, Code};
use github_ports::Annotation;
use grammar::Spelt;
use json_derive::Foreign;
use json_ports::{Format, Json, Text};
use machine::{Ended, FileOf, Request, State};
use machine_derive::Asking;
use pipeline::{Measure, Stepping, Walk};
use timer_ports::{Elapsed, ExactSeconds};

use crate::cone::{Crate, Metadata};
use crate::failure::Failure;
use crate::limits::{Judged, Limits};
use crate::named::StageName;

#[derive(Asking, Debug)]
pub(crate) struct Budgets {
    #[asks]
    limits: FileOf<Limits>,
    #[asks]
    metadata: FileOf<Metadata>,
    #[asks]
    timings: FileOf<Timings>,
}

impl TryFrom<&[Argument]> for Budgets {
    type Error = Failure;

    fn try_from(given: &[Argument]) -> Result<Budgets, Failure> {
        let [limits, metadata, timings] = given else { return Err(Failure::Usage) };
        Ok(Budgets { limits: limits.into(), metadata: metadata.into(), timings: timings.into() })
    }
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

#[derive(Foreign, Debug, serde::Deserialize)]
struct Unit {
    name: Crate,
    duration: ExactSeconds,
}

#[derive(strum::Display, Clone, Copy, Debug)]
#[strum(serialize_all = "lowercase")]
pub(crate) enum Measured {
    Compile,
    Test,
}

impl Timings {
    const OPENING: &'static str = "const UNIT_DATA = [";
    const CLOSING: &'static str = "];";
}

impl FromStr for Timings {
    type Err = Failure;

    fn from_str(text: &str) -> Result<Timings, Failure> {
        let Ok(lines) = Text::lined(text);
        let [opening, closing] = [Timings::OPENING, Timings::CLOSING].map(|line| Text::new(line.to_owned()));
        let inside = lines.iter().skip_while(|line| **line != opening).skip(1).take_while(|line| **line != closing);
        let data: Vec<String> = inside.map(ToString::to_string).collect();
        Json::read(&format!("[{}]", data.join("\n"))).map(Timings).map_err(Failure::Timings)
    }
}

impl State for Budgets {
    type Next = Ended<Result<Answer, Failure>>;

    fn next(self, read: Self::Answer) -> Ended<Result<Answer, Failure>> {
        Ended::new(Budgets::budgeted(read))
    }
}

impl Budgets {
    fn budgeted(read: <Budgets as Request>::Answer) -> Result<Answer, Failure> {
        let BudgetsAsks { limits: limited, metadata, timings } = read;
        let limits = limited?;
        let members = metadata?.members();
        let Timings(units) = timings?;
        let timed = units
            .into_iter()
            .filter(|unit| members.contains(&unit.name))
            .map(|unit| Ok((unit.name, Elapsed::try_from(unit.duration)?)))
            .collect::<Result<Vec<(Crate, Elapsed)>, Failure>>()?;
        let spent: BTreeMap<Crate, Elapsed> =
            BTreeMap::total(timed.into_iter().map(|(name, took)| BTreeMap::from([(name, took)])));
        Budgets::answered(&limits, Measured::Compile, spent, Vec::new())
    }

    pub(crate) fn answered(
        limits: &Limits,
        measured: Measured,
        spent: BTreeMap<Crate, Elapsed>,
        unfinished: Vec<Annotation>,
    ) -> Result<Answer, Failure> {
        let within = StageName::from(measured);
        let budgeted = spent
            .into_iter()
            .map(|(name, took)| limits.judged(&StageName::of(measured, &name), &within, took))
            .collect::<Result<Vec<Judged>, Failure>>()?;
        let over = budgeted.iter().any(|judged| matches!(judged, Judged::Over(_)));
        let code = if over || !unfinished.is_empty() { Code::Failed } else { Code::Passed };
        let shown = unfinished.into_iter().chain(budgeted.into_iter().map(|judged| match judged {
            Judged::Fitting(annotation) | Judged::Over(annotation) => annotation,
        }));
        Ok(Walk::stepped(Showing(Answer::new(code)), shown).0)
    }
}
