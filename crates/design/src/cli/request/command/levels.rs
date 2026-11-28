mod boundary;

use std::collections::BTreeMap;
use std::fmt;
use std::path::PathBuf;

use console_ports::Shown;
use design_messages::{OwnerHistory, Said};
use file_ports::{Bytes, Files};
use grammar::lines::Lines;
use invariants::Ignoring;
use json_ports::Json;
use pipeline::{Edges, Measure};
use store_ports::Store;
use timer_ports::Timeout;
use transcript_ports::Uuid;

use super::Ground;
use super::crew::{Model, Tape};
use crate::Outcome;
use crate::cli::failure::Failure;
use crate::cli::request::ignored::Ignored;
use crate::cli::uttered::Uttered;
use boundary::Labelling;
pub use boundary::{Labelled, Level, Placing};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Label {
    levels: PathBuf,
}

#[derive(Debug)]
pub struct Tree {
    edges: Edges<Uuid, Uuid>,
}

#[derive(Debug)]
struct Tally<'tree> {
    tree: &'tree Tree,
    labelled: &'tree [Labelled],
}

impl Label {
    const TIMEOUT: Timeout = Timeout::new(1800);

    pub fn new(levels: PathBuf) -> Label {
        Label { levels }
    }

    pub fn answered<F: Files, S: Store>(&self, ground: &Ground<'_, F, S>, tape: &Tape<'_>) -> Result<Uttered, Failure> {
        let history: Vec<Said> = ground.store().read(OwnerHistory)?;
        let labelling = Labelling::new(&history);
        let replies = tape.fanned(Model::Sonnet, labelling.prompts(), Label::TIMEOUT)?;
        let labelled = labelling.labelled(&replies);
        let lines = labelled.iter().map(Json::written).collect::<Result<Vec<String>, _>>().map_err(Failure::Render)?;
        let written = [lines.join("\n"), String::new()].join("\n");
        ground.files().write(&ground.resolved(&self.levels), Bytes::from(written.as_str()))?;
        let tree = Tree::planted(&labelled);
        let tally = Tally { tree: &tree, labelled: &labelled };
        Ok(Uttered::new(Shown::said(tally), Ok(Outcome::Labelled)))
    }
}

impl Tree {
    pub fn read(text: &str) -> Vec<Labelled> {
        Lines::from(text).into_iter().filter_map(|line| Json::read(&line).ignoring(Ignored::Unlabelled)).collect()
    }

    pub fn planted(labelled: &[Labelled]) -> Tree {
        let edges = Edges::total(labelled.iter().map(|label| match label.parent() {
            Some(parent) => Edges::edge(label.uuid().clone(), parent.clone()),
            None => Edges::node(label.uuid().clone()),
        }));
        Tree { edges }
    }

    pub fn level(&self, uuid: &Uuid) -> Level {
        Level::at(self.edges.depth(uuid))
    }

    pub fn ancestors<'tree>(&'tree self, uuid: &'tree Uuid) -> Vec<&'tree Uuid> {
        self.edges.ancestors(uuid)
    }

    pub fn held<'uuid>(&self, uuid: &'uuid Uuid) -> Option<&'uuid Uuid> {
        self.edges.targets(uuid).map(|_parents| uuid)
    }
}

impl fmt::Display for Tally<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let deep: BTreeMap<Level, usize> = Measure::total(
            self.labelled.iter().map(|label| BTreeMap::from([(self.tree.level(label.uuid()), 1_usize)])),
        );
        let named: BTreeMap<Option<Level>, usize> =
            Measure::total(self.labelled.iter().map(|label| BTreeMap::from([(label.level(), 1_usize)])));
        let agreeing =
            self.labelled.iter().filter(|label| label.level() == Some(self.tree.level(label.uuid()))).count();
        writeln!(formatter, "messages\t{}", self.labelled.len())?;
        deep.iter().try_for_each(|(level, count)| writeln!(formatter, "depth\t{level}\t{count}"))?;
        named.iter().try_for_each(|(level, count)| match level {
            Some(named_level) => writeln!(formatter, "labelled\t{named_level}\t{count}"),
            None => writeln!(formatter, "unlabelled\t{count}"),
        })?;
        writeln!(formatter, "agreeing\t{agreeing}")
    }
}
