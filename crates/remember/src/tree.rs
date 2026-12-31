use std::{fmt, iter};

use claude_ports::Prompt;
use console_ports::Shown;
use file_ports::{Location, Text};
use json_derive::{Foreign, Ours, Shaped};
use json_ports::{Json, JsonFailure};
use machine::Refusal;
use newtype_derive::{Deserialize, Display, Serialize};
use pipeline::{Stepping, Walk};

use crate::failure::Failure;
use crate::said::{Entry, Messages, Number, Quote, Said, Through};
use crate::task::Task;

#[derive(Deserialize, Shaped, Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct NodeId(u32);

#[derive(Deserialize, Display, Shaped, Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Label(String);

#[derive(
    Ours,
    Shaped,
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    serde::Serialize,
    serde::Deserialize,
    strum::Display,
)]
#[serde(rename_all = "lowercase")]
#[strum(serialize_all = "lowercase")]
pub enum Level {
    Ideal,
    High,
    Feature,
    Impl,
}

#[derive(Ours, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
struct Node {
    id: NodeId,
    level: Level,
    under: Option<NodeId>,
    label: Label,
    quotes: Messages,
}

#[derive(Ours, Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Tree {
    #[serde(default)]
    through: Through,
    nodes: Vec<Node>,
}

#[derive(Debug, Default)]
pub struct Picks(Vec<Node>);

#[derive(Foreign, Shaped, serde::Deserialize, Clone, Debug)]
pub struct Ruling {
    id: NodeId,
    level: Level,
    under: Option<NodeId>,
    label: Label,
    quotes: Vec<Number>,
}

#[derive(Debug)]
struct Grafting<'said> {
    tree: Tree,
    messages: &'said [Said],
}

#[derive(Ours, Debug, serde::Serialize)]
struct Outlined {
    id: NodeId,
    level: Level,
    under: Option<NodeId>,
    label: Label,
}

#[derive(Ours, Debug, serde::Serialize)]
struct Attaching {
    tree: Vec<Outlined>,
    messages: Vec<Entry>,
}

impl Tree {
    pub fn read(kept: Result<Text, Refusal>) -> Result<Tree, Failure> {
        match kept {
            Ok(text) => text.decoded::<Json, Tree>().map_err(Failure::Unrooted),
            Err(Refusal::Missing) => Ok(Tree::default()),
            Err(refused) => Err(Failure::Refused(refused)),
        }
    }

    pub fn written(&self) -> Result<Text, JsonFailure> {
        Json::Compact.written(self)
    }

    pub fn attaching(&self, messages: &[Said], scratch: &Location) -> Prompt<Ruling> {
        let attaching = Attaching { tree: self.outline(), messages: Entry::numbered(messages) };
        Task::Attaching.filing(&attaching, scratch)
    }

    pub fn searching(&self, stopped: &impl fmt::Display, scratch: &Location) -> Prompt<NodeId> {
        Task::Searching.about(stopped, &self.outline(), scratch)
    }

    #[must_use]
    pub fn grown(self, listed: Vec<Ruling>, messages: &[Said]) -> Tree {
        let through = self.through.clone().filing(messages);
        let tree = Walk::stepped(Grafting { tree: self, messages }, listed).tree;
        Tree { through, ..tree }
    }

    pub fn since(&self, history: &[Said]) -> Vec<Said> {
        self.through.since(history)
    }

    pub fn picked(&self, listed: Vec<NodeId>) -> Picks {
        let reached: Vec<&Node> = listed.into_iter().flat_map(|id| Node::beneath(&self.nodes, id)).collect();
        let distinct = reached
            .iter()
            .enumerate()
            .filter(|(at, node)| reached.iter().take(*at).all(|earlier| earlier.id != node.id))
            .map(|(_at, node)| (*node).clone());
        let mut picked: Vec<Node> = distinct.collect();
        picked.sort_by_key(|node| node.level);
        Picks(picked)
    }

    pub fn summits(&self, history: &[Said]) -> Shown {
        let tops = self.nodes.iter().filter(|node| matches!(node.level, Level::Ideal | Level::High));
        let mut ordered: Vec<&Node> = tops.collect();
        ordered.sort_by_key(|node| node.level);
        let lines = ordered.into_iter().map(|node| {
            let beneath = Node::beneath(&self.nodes, node.id);
            let under: Messages = beneath.into_iter().map(|each| each.quotes.clone()).collect();
            let newest = history.iter().filter(|said| under.holding(said).is_some()).max();
            format!("- {node}{}\n", newest.map_or_default(|said| format!(" ({})", said.dated())))
        });
        Shown::said(lines.collect::<String>())
    }

    fn outline(&self) -> Vec<Outlined> {
        self.nodes.iter().map(Node::outlined).collect()
    }

    fn grafted(self, grown: Ruling, messages: &[Said]) -> Tree {
        let quotes = Messages::numbered(&grown.quotes, messages);
        let known = |id: NodeId| self.nodes.iter().any(|node| node.id == id);
        let under = grown.under.filter(|parent| known(*parent));
        let nodes = if known(grown.id) {
            self.nodes.into_iter().map(|node| node.gained(grown.id, &quotes)).collect()
        } else {
            let node = Node { id: grown.id, level: grown.level, under, label: grown.label, quotes };
            self.nodes.into_iter().chain([node]).collect()
        };
        Tree { nodes, ..self }
    }
}

impl<'said> Stepping for Grafting<'said> {
    type Item = Ruling;

    fn stepped(self, grown: Ruling) -> Grafting<'said> {
        Grafting { tree: self.tree.grafted(grown, self.messages), messages: self.messages }
    }
}

impl Picks {
    const HEADING: &'static str = "Earlier owner words bearing on this, by level, then by ruling; each is its message's short uuid, the day it \
         was said and the words verbatim:";
    const UNFILED: &'static str = "unfiled";

    pub fn among(&self, history: &[Said], fresh: &[Said]) -> Vec<Said> {
        let filed: Messages = self.0.iter().map(|node| node.quotes.clone()).collect();
        let held = history.iter().filter(|said| filed.holding(said).is_some());
        let beyond = fresh.iter().filter(|said| filed.holding(said).is_none());
        let mut read: Vec<Said> = held.chain(beyond).cloned().collect();
        read.sort();
        read
    }

    pub fn shown(&self, quotes: &[Quote]) -> Option<Shown> {
        let home = |quote: &Quote| self.0.iter().position(|node| node.quotes.quoting(quote).is_some());
        let section = |at: Option<usize>, titled: String| {
            let lines = quotes.iter().filter(|quote| home(quote) == at).map(|quote| format!("  {quote}\n"));
            let shown = lines.collect::<Vec<String>>();
            shown.first().map(|_first| format!("{titled}\n{}", shown.concat()))
        };
        let shelved = self.0.iter().enumerate().filter_map(|(at, node)| section(Some(at), node.to_string()));
        let unfiled = section(None, Picks::UNFILED.to_owned());
        let sections = iter::once(format!("{}\n", Picks::HEADING)).chain(shelved).chain(unfiled);
        quotes.first().map(|_first| Shown::said(sections.collect::<String>()))
    }
}

impl Node {
    fn beneath(nodes: &[Node], id: NodeId) -> Vec<&Node> {
        let below = |above: &Vec<&Node>| -> Option<Vec<&Node>> {
            let next: Vec<&Node> = nodes
                .iter()
                .filter(|node| above.iter().any(|parent| node.under == Some(parent.id) && node.id != parent.id))
                .collect();
            next.first().map(|_first| next.clone())
        };
        let root = nodes.iter().find(|node| node.id == id).map(|node| vec![node]);
        iter::successors(root, below).take(nodes.len()).flatten().collect()
    }

    fn gained(self, id: NodeId, quotes: &Messages) -> Node {
        if self.id == id { Node { quotes: [self.quotes, quotes.clone()].into_iter().collect(), ..self } } else { self }
    }

    fn outlined(&self) -> Outlined {
        Outlined { id: self.id, level: self.level, under: self.under, label: self.label.clone() }
    }
}

impl fmt::Display for Node {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.level, self.label)
    }
}
