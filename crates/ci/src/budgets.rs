use std::collections::BTreeMap;
use std::process::ExitCode;
use std::time::Duration;

use console_ports::Answer;
use file_ports::Text;
use github_ports::{Annotation, Level, Message};
use grammar::lines::Lines;
use json_ports::Json;
use machine::{Answerer, Driven, Ended, Played, Read, Refusal, State, Tape};
use pipeline::{Measure, Stepping, Verdict, Walk};

use crate::cone::{Crate, Metadata};
use crate::failure::Failure;
use crate::limits::{Seconds, Stage, Took};
use crate::named::{File, StageName};
use crate::timed::Judged;

#[derive(Clone, Debug)]
pub struct Budgets {
    limits: File,
    metadata: File,
    timings: File,
}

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

#[derive(State, Debug)]
#[state(Next = Ended<Result<Answer, Failure>>, by = Budgets::reading)]
struct Reading {
    #[asks]
    reads: Vec<Read>,
    budgets: Budgets,
}

impl Budgets {
    const OPENING: &'static str = "const UNIT_DATA = [";
    const CLOSING: &'static str = "];";

    pub(crate) fn new([limits, metadata, timings]: [File; 3]) -> Budgets {
        Budgets { limits, metadata, timings }
    }

    pub(crate) fn played<A: Answerer>(self, tape: Tape<A>) -> Played<Result<Answer, Failure>> {
        Reading { reads: File::reads(&self.inputs()), budgets: self }.driven(tape)
    }

    fn inputs(&self) -> [File; 3] {
        [self.limits.clone(), self.metadata.clone(), self.timings.clone()]
    }

    fn units(timings: &Text) -> Result<Vec<Unit>, Failure> {
        let lines = Lines::from(timings.read()).into_iter();
        let data: Vec<String> = lines
            .skip_while(|line| line != Budgets::OPENING)
            .skip(1)
            .take_while(|line| line != Budgets::CLOSING)
            .collect();
        Json::read(&format!("[{}]", data.join("\n"))).map_err(Failure::Timings)
    }

    fn judged([limits, metadata, timings]: [Text; 3]) -> Result<Answer, Failure> {
        let stages = Stage::read_all(&limits)?;
        let members = Metadata::read(&metadata)?.members();
        let timed = Budgets::units(&timings)?
            .into_iter()
            .filter(|unit| members.contains(&unit.name))
            .map(|unit| Ok((unit.name, unit.duration.spanned()?)))
            .collect::<Result<Vec<(Crate, Duration)>, Failure>>()?;
        let spent: BTreeMap<Crate, Duration> =
            BTreeMap::total(timed.into_iter().map(|(name, took)| BTreeMap::from([(name, took)])));
        Budgets::answered(&stages, Measured::Compile, spent, Vec::new())
    }

    pub(crate) fn answered(
        stages: &BTreeMap<StageName, Stage>,
        measured: Measured,
        spent: BTreeMap<Crate, Duration>,
        unfinished: Vec<Annotation>,
    ) -> Result<Answer, Failure> {
        let named: Vec<(StageName, Took)> =
            spent.into_iter().map(|(name, took)| (measured.stage(&name), Took::from(took))).collect();
        let judged = named.iter().map(|(stage, took)| {
            let within = stages.get(&measured.within());
            match stages.get(stage).or(within) {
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

    fn reading(state: Reading, read: Vec<Result<Text, Refusal>>) -> Ended<Result<Answer, Failure>> {
        let Reading { budgets, .. } = state;
        Ended(File::texts(budgets.inputs(), read).and_then(Budgets::judged))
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
