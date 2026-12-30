use std::collections::BTreeMap;
use std::iter;
use std::str::FromStr;
use std::time::Duration;

use github_ports::{Annotation, Level, Message};
use json_derive::Foreign;
use json_ports::Format;
use newtype::Newtype;
use pipeline::{Limit, Measure, Verdict};
use timer_ports::{Elapsed, ExactSeconds};
use toml_ports::Toml;

use crate::failure::Failure;
use crate::named::StageName;

#[derive(Foreign, Debug, serde::Deserialize)]
pub(crate) struct Limits(BTreeMap<StageName, Stage>);

#[derive(Debug)]
pub(crate) enum Judged {
    Fitting(Annotation),
    Over(Annotation),
}

#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Stage {
    within: Option<StageName>,
    warn: ExactSeconds,
    block: Option<ExactSeconds>,
}

impl FromStr for Limits {
    type Err = Failure;

    fn from_str(text: &str) -> Result<Limits, Failure> {
        Toml::read::<Limits>(text)?.fitted()
    }
}

impl Stage {
    fn judged(&self, stage: &StageName, spent: Elapsed) -> Result<Judged, Failure> {
        let (warn, took) = (self.warn, ExactSeconds::from(spent));
        let blocking = self.block.map(Elapsed::try_from).transpose()?.unwrap_or(Elapsed::from(Duration::MAX));
        let block = self.block.map_or_else(|| String::from("none, so it reports only"), |block| format!("{block} s"));
        Ok(match Limit::warned(Elapsed::try_from(warn)?, blocking).judged(&spent) {
            Verdict::Within => Judged::Fitting(Annotation::new(
                Level::Notice,
                Message::new(format!("{stage}: within warn {warn} s and block {block}, took {took} s")),
            )),
            Verdict::Warned => Judged::Fitting(Annotation::new(
                Level::Warning,
                Message::new(format!("{stage}: above warn {warn} s, within block {block}, took {took} s")),
            )),
            Verdict::Over => Judged::Over(Annotation::new(
                Level::Error,
                Message::new(format!("{stage}: above block {block}, took {took} s")),
            )),
        })
    }
}

impl Limits {
    pub(crate) fn staged(self, stage: &StageName) -> Result<Limits, Failure> {
        if self.0.contains_key(stage) { Ok(self) } else { Err(Failure::Unlimited(stage.clone())) }
    }

    pub(crate) fn judged(&self, stage: &StageName, within: &StageName, spent: Elapsed) -> Result<Judged, Failure> {
        match self.0.get(stage).or_else(|| self.0.get(within)) {
            Some(limit) => limit.judged(stage, spent),
            None => Ok(Judged::Over(Annotation::new(
                Level::Error,
                Message::new(format!(
                    "{stage}: the limits hold no budget for it, took {} s",
                    ExactSeconds::from(spent)
                )),
            ))),
        }
    }

    fn fitted(self) -> Result<Limits, Failure> {
        let parents: BTreeMap<&StageName, &StageName> =
            self.0.iter().filter_map(|(name, stage)| stage.within.as_ref().map(|parent| (name, parent))).collect();
        let unknown = parents.values().copied().filter(|parent| !self.0.contains_key(*parent)).min();
        unknown.map_or(Ok(()), |parent| Err(Failure::Unknown(parent.clone())))?;
        let looped = parents.iter().find(|(stage, parent)| {
            let above = iter::successors(Some(**parent), |held| parents.get(held).copied());
            above.take(parents.len()).any(|ancestor| ancestor == **stage)
        });
        looped.map_or(Ok(()), |(stage, _parent)| Err(Failure::Looped((*stage).clone())))?;
        let blocks = self
            .0
            .iter()
            .filter_map(|(name, stage)| stage.block.map(|block| (name, block)))
            .map(|(name, block)| Ok((name, Elapsed::try_from(block)?)))
            .collect::<Result<BTreeMap<&StageName, Elapsed>, Failure>>()?;
        let within = |parent: &StageName| {
            let children = blocks.iter().filter(|(child, _)| parents.get(*child).copied() == Some(parent));
            Elapsed::total(children.map(|(_, block)| *block))
        };
        let over = blocks.iter().find(|(name, block)| within(name) > **block).map(|(name, _)| (*name).clone());
        over.map_or(Ok(self), |name| Err(Failure::Overspent(name)))
    }
}
