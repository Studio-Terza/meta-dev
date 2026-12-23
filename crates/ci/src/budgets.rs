use std::collections::BTreeMap;

use console_ports::{Answer, Exit};
use file_ports::Text;
use github_ports::{Annotation, Level, Message};
use grammar::lines::Lines;
use json_ports::Json;
use pipeline::{Measure, Stepping, Verdict, Walk};
use timer_ports::Elapsed;

use crate::cone::{Crate, Metadata};
use crate::failure::Failure;
use crate::limits::Stage;
use crate::named::{File, StageName};
use crate::timed::Judged;
use crate::transform::{Outputs, Transform};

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
    duration: Elapsed,
}

#[derive(strum::IntoStaticStr, Clone, Copy, Debug)]
#[strum(serialize_all = "lowercase")]
pub(crate) enum Measured {
    Compile,
    Test,
}

impl Transform for Budgets {
    type Texts = [Text; 3];

    fn inputs(&self) -> Vec<File> {
        vec![self.limits.clone(), self.metadata.clone(), self.timings.clone()]
    }

    fn judged(&self, texts: [Text; 3]) -> Result<Outputs, Failure> {
        Budgets::budgeted(texts).map(Outputs::new)
    }
}

impl Budgets {
    const OPENING: &'static str = "const UNIT_DATA = [";
    const CLOSING: &'static str = "];";

    pub(crate) fn new([limits, metadata, timings]: [File; 3]) -> Budgets {
        Budgets { limits, metadata, timings }
    }

    fn units(timings: &Text) -> Result<Vec<Unit>, Failure> {
        let [opening, closing] = [Budgets::OPENING, Budgets::CLOSING].map(Text::from);
        let lines = Lines::from(timings).into_iter();
        let data = lines.skip_while(|line| *line != opening).skip(1).take_while(|line| *line != closing);
        let listed = Text::from("\n").separating(data);
        Json::read(&Text::told(&format_args!("[{listed}]"))).map_err(Failure::Timings)
    }

    fn budgeted([limits, metadata, timings]: [Text; 3]) -> Result<Answer, Failure> {
        let stages = Stage::read_all(&limits)?;
        let members = Metadata::read(&metadata)?.members();
        let timed = Budgets::units(&timings)?.into_iter().filter(|unit| members.contains(&unit.name));
        let spent = BTreeMap::total(timed.map(|unit| BTreeMap::from([(unit.name, unit.duration)])));
        Ok(Budgets::answered(&stages, Measured::Compile, spent, Vec::new()))
    }

    pub(crate) fn answered(
        stages: &BTreeMap<StageName, Stage>,
        measured: Measured,
        spent: BTreeMap<Crate, Elapsed>,
        unfinished: Vec<Annotation>,
    ) -> Answer {
        let judged = spent.into_iter().map(|(name, took)| {
            let stage = measured.stage(&name);
            let unlimited = || {
                let said = Message::new(format!("{stage}: the limits hold no budget for it, took {took} s"));
                (Verdict::Over, Annotation::new(Level::Error, said))
            };
            stages.get(&stage).or_else(|| stages.get(&measured.within())).map_or_else(unlimited, |limit| {
                let verdict = limit.judged(took);
                (verdict, Judged::new(&stage, limit, verdict, took).annotation())
            })
        });
        let annotated: Vec<(Verdict, Annotation)> = judged.collect();
        let over = annotated.iter().any(|(verdict, _annotation)| *verdict == Verdict::Over);
        let code = if over || !unfinished.is_empty() { Exit::Failed } else { Exit::Clean };
        let shown = unfinished.into_iter().chain(annotated.into_iter().map(|(_verdict, annotation)| annotation));
        Walk::stepped(Showing(Answer::from(code)), shown).0
    }
}

impl Measured {
    const COMPILING: &'static str = "test-compile";
    const RUNNING: &'static str = "test-run";

    pub(crate) fn stage(self, name: &Crate) -> StageName {
        let measured: &'static str = self.into();
        StageName::new(Text::told(&format_args!("{measured} {name}")))
    }

    fn within(self) -> StageName {
        StageName::new(Text::from(match self {
            Measured::Compile => Measured::COMPILING,
            Measured::Test => Measured::RUNNING,
        }))
    }
}
