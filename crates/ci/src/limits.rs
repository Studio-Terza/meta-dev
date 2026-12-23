use std::collections::BTreeMap;

use file_ports::Text;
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
    pub warn: Elapsed,
    pub block: Option<Elapsed>,
}

impl Stage {
    pub(crate) fn read(text: &Text, stage: &StageName) -> Result<Stage, Failure> {
        let mut stages = Stage::read_all(text)?;
        stages.remove(stage).ok_or_else(|| Failure::Unlimited(stage.clone()))
    }

    pub(crate) fn judged(&self, spent: Elapsed) -> Verdict {
        Limit::warned(self.warn, self.block).judged(&spent)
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
        let blocks: BTreeMap<&StageName, Elapsed> =
            self.0.iter().filter_map(|(name, stage)| stage.block.map(|block| (name, block))).collect();
        let within = |parent: &StageName| {
            let children = blocks.iter().filter(|(child, _)| tree.ancestors(child).first() == Some(&&parent));
            Elapsed::total(children.map(|(_, block)| *block))
        };
        let over = blocks.iter().find(|(name, block)| within(name) > **block).map(|(name, _)| (*name).clone());
        over.map_or(Ok(self.0), |name| Err(Failure::Overspent(name)))
    }
}
