use std::collections::BTreeMap;
use std::fmt;
use std::process::ExitCode;
use std::time::Duration;

use console_ports::Answer;
use file_ports::Text;
use github_ports::{Annotation, Level, Message};
use grammar::lines::Lines;
use json_ports::Json;
use machine::{Answerer, Driven, Ended, Next, Played, Read, Refusal, Tape, steps};
use pipeline::Verdict;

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

#[derive(Debug, serde::Deserialize)]
struct Unit {
    name: Crate,
    duration: Seconds,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Measured {
    Compile,
    Test,
}

#[derive(Next, Debug)]
enum Gathered {
    Gathering(Gathering),
    Ended(Ended<Result<Answer, Failure>>),
}

#[steps]
impl Budgets {
    const OPENING: &'static str = "const UNIT_DATA = [";
    const CLOSING: &'static str = "];";

    pub(crate) fn new([limits, metadata, timings]: [File; 3]) -> Budgets {
        Budgets { limits, metadata, timings }
    }

    pub(crate) fn played<A: Answerer>(self, tape: Tape<A>) -> Played<Result<Answer, Failure>> {
        let read = Read(self.limits.asked());
        Gathering { read, file: self.limits.clone(), budgets: self, read_so_far: Vec::new() }.driven(tape)
    }

    fn inputs(&self) -> [&File; 3] {
        [&self.limits, &self.metadata, &self.timings]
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

    fn judged(texts: Vec<Result<Text, Failure>>) -> Result<Answer, Failure> {
        let [limits, metadata, timings] = Budgets::texts(texts)?;
        let stages = Stage::read_all(&limits)?;
        let members = Metadata::read(&metadata)?.members();
        let timed = Budgets::units(&timings)?
            .into_iter()
            .filter(|unit| members.contains(&unit.name))
            .map(|unit| Ok((unit.name, unit.duration.spanned()?)))
            .collect::<Result<Vec<(Crate, Duration)>, Failure>>()?;
        let spent = timed.into_iter().fold(BTreeMap::new(), |mut spent: BTreeMap<Crate, Duration>, (name, took)| {
            *spent.entry(name).or_default() += took;
            spent
        });
        Budgets::answered(&stages, Measured::Compile, spent, Vec::new())
    }

    pub(crate) fn answered(
        stages: &BTreeMap<StageName, Stage>,
        measured: Measured,
        spent: BTreeMap<Crate, Duration>,
        unfinished: Vec<Annotation>,
    ) -> Result<Answer, Failure> {
        let named: Vec<(StageName, Took)> = spent
            .into_iter()
            .map(|(name, took)| (StageName::new(format!("{measured} {name}")), Took::from(took)))
            .collect();
        let judged = named.iter().map(|(stage, took)| match stages.get(stage) {
            Some(limit) => {
                let verdict = limit.judged(*took)?;
                Ok((verdict, Judged::new(stage, limit, verdict, *took).annotation()))
            }
            None => Ok((
                Verdict::Over,
                Annotation::new(
                    Level::Error,
                    Message::new(format!("{stage}: the limits hold no budget for it, took {took}")),
                ),
            )),
        });
        let annotated = judged.collect::<Result<Vec<(Verdict, Annotation)>, Failure>>()?;
        let over = annotated.iter().any(|(verdict, _annotation)| *verdict == Verdict::Over);
        let code = if over || !unfinished.is_empty() { ExitCode::FAILURE } else { ExitCode::SUCCESS };
        let shown = unfinished.into_iter().chain(annotated.into_iter().map(|(_verdict, annotation)| annotation));
        Ok(shown.fold(Answer::new(code), Answer::showing))
    }

    pub(crate) fn texts(texts: Vec<Result<Text, Failure>>) -> Result<[Text; 3], Failure> {
        let [first, second, third] = <[Result<Text, Failure>; 3]>::try_from(texts).map_err(|_unread| Failure::Usage)?;
        Ok([first?, second?, third?])
    }

    #[asks(read: Read)]
    fn gathering(
        file: File,
        budgets: Budgets,
        read_so_far: Vec<Result<Text, Failure>>,
        answered: Result<Text, Refusal>,
    ) -> Gathered {
        let text = answered.map_err(|said| Failure::Unreadable { path: file, said });
        let texts: Vec<Result<Text, Failure>> = read_so_far.into_iter().chain([text]).collect();
        let following = budgets.inputs().get(texts.len()).map(|next| (*next).clone());
        match following {
            Some(next) => {
                Gathered::Gathering(Gathering { read: Read(next.asked()), file: next, budgets, read_so_far: texts })
            }
            None => Gathered::Ended(Ended(Budgets::judged(texts))),
        }
    }
}

impl fmt::Display for Measured {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Measured::Compile => formatter.write_str("compile"),
            Measured::Test => formatter.write_str("test"),
        }
    }
}
