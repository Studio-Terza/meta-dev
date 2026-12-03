use std::collections::BTreeMap;
use std::fmt;
use std::time::Duration;

use file_ports::Text;
use newtype::{Deserialize, Display, Newtype};
use pipeline::{Edges, Limit, Measure, Verdict};
use timer_ports::Elapsed;
use toml_ports::Toml;

use crate::failure::Failure;
use crate::named::StageName;

#[derive(Debug, serde::Deserialize)]
struct Limits(BTreeMap<StageName, Stage>);

#[derive(Clone, Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Stage {
    pub within: Option<StageName>,
    pub warn: Seconds,
    pub block: Option<Seconds>,
}

#[derive(Newtype, Deserialize, Display, Clone, Copy, Debug, PartialEq, PartialOrd)]
pub(crate) struct Seconds(f64);

#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub(crate) struct Took(Duration);

impl Seconds {
    pub(crate) fn spanned(self) -> Result<Duration, Failure> {
        Ok(Duration::try_from_secs_f64(self.0)?)
    }
}

impl Stage {
    pub(crate) fn read(text: &Text, stage: &StageName) -> Result<Stage, Failure> {
        let mut stages = Stage::read_all(text)?;
        stages.remove(stage).ok_or_else(|| Failure::Unlimited(stage.clone()))
    }

    pub(crate) fn judged(&self, spent: Took) -> Result<Verdict, Failure> {
        let block = self.block.map(Seconds::spanned).transpose()?.unwrap_or(Duration::MAX);
        Ok(Limit::warned(Took(self.warn.spanned()?), Took(block)).judged(&spent))
    }

    pub(crate) fn read_all(text: &Text) -> Result<BTreeMap<StageName, Stage>, Failure> {
        let limits: Limits = Toml::read(text.read())?;
        limits.fitted()
    }
}

impl Limits {
    fn fitted(self) -> Result<BTreeMap<StageName, Stage>, Failure> {
        let tree: Edges<&StageName, &StageName> =
            Edges::total(self.0.iter().map(|(name, stage)| match &stage.within {
                Some(parent) => Edges::edge(name, parent),
                None => Edges::node(name),
            }));
        let unknown = tree.reached().into_iter().find(|parent| !self.0.contains_key(**parent));
        unknown.map_or(Ok(()), |parent| Err(Failure::Unknown((*parent).clone())))?;
        let looped = tree.nodes().find(|stage| tree.ancestors(stage).contains(stage));
        looped.map_or(Ok(()), |stage| Err(Failure::Looped((*stage).clone())))?;
        let blocks = self
            .0
            .iter()
            .filter_map(|(name, stage)| stage.block.map(|block| (name, block)))
            .map(|(name, block)| Ok((name, block.spanned()?)))
            .collect::<Result<BTreeMap<&StageName, Duration>, Failure>>()?;
        let within = |parent: &StageName| {
            let children = blocks.iter().filter(|(child, _)| tree.ancestors(child).first() == Some(&&parent));
            Duration::total(children.map(|(_, block)| *block))
        };
        let over = blocks.iter().find(|(name, block)| within(name) > **block).map(|(name, _)| (*name).clone());
        over.map_or(Ok(self.0), |name| Err(Failure::Overspent(name)))
    }
}

impl From<Duration> for Took {
    fn from(spent: Duration) -> Took {
        Took(spent)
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
