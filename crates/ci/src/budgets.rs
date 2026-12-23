use std::collections::BTreeMap;

use cargo_ports::Unit;
use console_ports::{Answer, Argument, Exit};
use file_ports::{Joint, Text};
use github_ports::Annotation;
use pipeline::Measure;
use timer_ports::Elapsed;
use variant_ports::Meaning;

use crate::cone::{Crate, Metadata};
use crate::failure::Failure;
use crate::limits::Stage;
use crate::named::{Argued, File, StageName};
use crate::timed::Judged;
use crate::transform::{Outputs, Transform};

#[derive(Clone, Debug)]
pub struct Budgets {
    limits: File,
    metadata: File,
    timings: File,
}

#[derive(strum::Display, strum::EnumMessage, Clone, Copy, Debug)]
#[strum(serialize_all = "lowercase")]
pub(crate) enum Measured {
    #[strum(message = "test-compile")]
    Compile,
    #[strum(message = "test-run")]
    Test,
}

#[derive(derive_more::Display, Debug)]
#[display("{measured} {name}")]
struct Each<'named> {
    measured: Measured,
    name: &'named Crate,
}

impl Argued for Budgets {
    fn argued(given: &[Argument]) -> Option<Budgets> {
        let [limits, metadata, timings] = given else { return None };
        Some(Budgets { limits: File::from(limits), metadata: File::from(metadata), timings: File::from(timings) })
    }
}

impl Transform for Budgets {
    fn inputs(&self) -> Vec<File> {
        [&self.limits, &self.metadata, &self.timings].map(File::clone).to_vec()
    }

    fn judged(&self, texts: &[Text]) -> Result<Outputs, Failure> {
        let [limits, metadata, timings] = texts else { return Err(Failure::Usage) };
        let stages = Stage::read_all(limits)?;
        let members = Metadata::read(metadata)?.members();
        let units = Unit::timed(timings).map_err(Failure::Timings)?;
        let timed = units.into_iter().map(|unit| (Crate::new(unit.name), unit.duration));
        let ours = timed.filter(|(name, _took)| members.contains(name));
        let spent = BTreeMap::total(ours.map(|unit| BTreeMap::from([unit])));
        Ok(Outputs::new(Measured::Compile.answered(&stages, spent, Vec::new())))
    }
}

impl Measured {
    pub(crate) fn stage(self, name: &Crate) -> StageName {
        StageName::new(Text::told(&Each { measured: self, name }))
    }

    pub(crate) fn answered(
        self,
        stages: &BTreeMap<StageName, Stage>,
        spent: BTreeMap<Crate, Elapsed>,
        unfinished: Vec<Annotation>,
    ) -> Answer {
        let within = stages.get(&StageName::new(Text::told(&self.meaning())));
        let judged: Vec<(Exit, Annotation)> = spent
            .into_iter()
            .map(|(name, took)| {
                let stage = self.stage(&name);
                let each = Judged::new(&stage, stages.get(&stage).or(within), took);
                (each.exit(), each.annotation())
            })
            .collect();
        let failed = !unfinished.is_empty() || judged.iter().any(|(exit, _annotation)| *exit == Exit::Failed);
        let exit = if failed { Exit::Failed } else { Exit::Clean };
        let shown = unfinished.into_iter().chain(judged.into_iter().map(|(_exit, annotation)| annotation));
        Answer::from(exit).showing(Joint::Run.joining(shown))
    }
}
