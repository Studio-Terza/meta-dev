use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;
use std::time::Duration;

use dispatch_ports::Shell;
use file_ports::Files;
use pipeline::{Edges, Limit, Measure, Verdict};
use timer_ports::{Clock, Elapsed};
use toml_ports::Toml;

use crate::failure::Failure;
use crate::ports::Ports;

#[derive(Debug, serde::Deserialize)]
struct Limits(BTreeMap<String, Stage>);

#[derive(Clone, Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Stage {
    within: Option<String>,
    warn: f64,
    block: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub(crate) struct Took(Duration);

impl Stage {
    pub(crate) fn read(
        ports: &Ports<'_, impl Files, impl Clock, impl Shell>,
        path: &Path,
        stage: &str,
    ) -> Result<Stage, Failure> {
        let limits: Limits = Toml::read(&ports.read(path)?)?;
        let mut stages = limits.fitted()?;
        stages.remove(stage).ok_or_else(|| Failure::Unlimited(stage.to_owned()))
    }

    pub(crate) fn judged(&self, spent: Took) -> Result<Verdict, Failure> {
        let [warn, block] = [self.warn, self.block].map(Duration::try_from_secs_f64);
        Ok(Limit::warned(Took(warn?), Took(block?)).judged(&spent))
    }

    pub(crate) fn warn(&self) -> f64 {
        self.warn
    }

    pub(crate) fn block(&self) -> f64 {
        self.block
    }
}

impl Limits {
    fn fitted(self) -> Result<BTreeMap<String, Stage>, Failure> {
        let tree: Edges<&str, &str> = Edges::total(self.0.iter().map(|(name, stage)| match &stage.within {
            Some(parent) => Edges::edge(name.as_str(), parent.as_str()),
            None => Edges::node(name.as_str()),
        }));
        let unknown = tree.reached().into_iter().find(|parent| !self.0.contains_key(**parent));
        unknown.map_or(Ok(()), |parent| Err(Failure::Unknown(String::from(*parent))))?;
        let looped = tree.nodes().find(|stage| tree.ancestors(stage).contains(stage));
        looped.map_or(Ok(()), |stage| Err(Failure::Looped(String::from(*stage))))?;
        let blocks = self
            .0
            .iter()
            .map(|(name, stage)| Ok((name.as_str(), Duration::try_from_secs_f64(stage.block)?)))
            .collect::<Result<BTreeMap<&str, Duration>, Failure>>()?;
        let within = |parent: &str| {
            let children = blocks.iter().filter(|(child, _)| tree.ancestors(child).first() == Some(&&parent));
            Duration::total(children.map(|(_, block)| *block))
        };
        let over = blocks.iter().find(|(name, block)| within(name) > **block).map(|(name, _)| String::from(*name));
        over.map_or(Ok(self.0), |name| Err(Failure::Overspent(name)))
    }
}

impl From<Elapsed> for Took {
    fn from(spent: Elapsed) -> Took {
        Took(Duration::from(spent))
    }
}

impl fmt::Display for Took {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:.1} s", self.0.as_secs_f64())
    }
}
