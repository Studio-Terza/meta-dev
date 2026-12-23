use std::collections::{BTreeMap, BTreeSet};
use std::iter;
use std::ops::Not;

use design_messages::{Cited, Said};
use json_derive::Ours;
use json_ports::Json;
use newtype_derive::{Deserialize, Display, Newtype, Serialize};
use transcript_ports::{Body, Instant, Uuid};

use claude_ports::{Long, Model, Prompt, Reply, Unreplied};
use dispatch_ports::Unanswered;
use file_ports::{Joint, Text};
use machine::Refusal;
use pipeline::{Measure, Stepping, Walk};

use super::super::answers::{Heading, Shelf, Unread};
use super::super::asking::{Stopped, Task};
use crate::cli::request::Place;
use crate::cli::request::ignored::Ignored;
use invariants::Ignoring;
use number_ports::{Count, Ordinal};

#[derive(Newtype, Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct NodeId(Count);

#[derive(Newtype, Deserialize, Display, Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Label(Text);

#[derive(
    Ours, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize, strum::Display,
)]
#[serde(rename_all = "lowercase")]
#[strum(serialize_all = "lowercase")]
pub enum Level {
    Ideal,
    High,
    Feature,
    Impl,
}

#[derive(Ours, derive_more::Display, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[display("{level}: {label}")]
pub struct Node {
    id: NodeId,
    level: Level,
    under: Option<NodeId>,
    label: Label,
    quotes: Vec<Uuid>,
}

#[derive(Ours, Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Tree {
    through: Option<Instant>,
    nodes: Vec<Node>,
}

#[derive(Debug)]
pub struct Picks {
    pub said: Vec<Said>,
    pub shelves: Vec<Shelf>,
}

#[derive(Debug, serde::Deserialize)]
struct Grown {
    id: NodeId,
    level: Level,
    under: Option<NodeId>,
    label: Label,
    quotes: Vec<Count>,
}

#[derive(Debug)]
pub struct Growth(Vec<Grown>);

impl Growth {
    pub fn heard(reply: &Reply) -> Option<Growth> {
        reply.listed().ignoring(Ignored::Unpicked).map(Growth)
    }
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
struct Entry {
    n: Ordinal,
    body: Body,
}

#[derive(Ours, Debug, serde::Serialize)]
struct Attaching {
    tree: Vec<Outlined>,
    messages: Vec<Entry>,
}

#[derive(derive_more::Display, Clone, Copy, Debug)]
#[display("planted {nodes} rulings, {ideals} of them ideals\n")]
pub struct Census {
    ideals: Count,
    nodes: Count,
}

#[derive(Debug)]
pub struct Planted {
    tree: Tree,
    unread: Unread,
}

#[derive(derive_more::Display, Debug)]
enum Summit<'tree> {
    #[display("- {node} ({short}, {day})")]
    Cited { node: &'tree Node, short: Text, day: Text },
    #[display("- {_0}")]
    Uncited(&'tree Node),
}

impl Entry {
    fn numbered(messages: &[Said]) -> Vec<Entry> {
        messages
            .iter()
            .zip(Ordinal::every())
            .map(|(said, n)| Entry { n, body: said.made(|_uuid, _at, body| body.clone()) })
            .collect()
    }
}

impl Tree {
    pub fn building(history: &[Said], scratch: &Place) -> Long {
        let said = Text::told(&Task::Building.over(&Entry::numbered(history)));
        scratch.at(|directory| Long { said, model: Model::Sonnet, directory })
    }

    pub fn slicing(&self, slice: &[Said], scratch: &Place) -> Long {
        let attaching = Attaching { tree: self.outline(), messages: Entry::numbered(slice) };
        let said = Text::told(&Task::Attaching.over(&attaching));
        scratch.at(|directory| Long { said, model: Model::Sonnet, directory })
    }

    pub fn attaching(&self, messages: &[Said], scratch: &Place) -> Prompt {
        let attaching = Attaching { tree: self.outline(), messages: Entry::numbered(messages) };
        let said = Text::told(&Task::Attaching.over(&attaching));
        scratch.at(|directory| Prompt { said, model: Model::Haiku, directory })
    }

    pub fn searching(&self, message: &Body, scratch: &Place) -> Prompt {
        let said = Text::told(&Stopped { said: message, asking: Task::Searching.over(&self.outline()) });
        scratch.at(|directory| Prompt { said, model: Model::Haiku, directory })
    }

    #[must_use]
    pub fn grown(self, growth: Growth, messages: &[Said]) -> Tree {
        let last = messages.last().map(|said| said.made(|_uuid, at, _body| at.clone()));
        let through = self.through.clone().max(last);
        let tree = Walk::stepped(Grafting { tree: self, messages }, growth.0).tree;
        Tree { through, ..tree }
    }

    pub fn read(planted: Result<Text, Refusal>) -> Option<Tree> {
        let text = planted.ignoring(Ignored::Unplanted)?;
        Json::read::<Tree>(&text).ignoring(Ignored::Unplanted)
    }

    pub fn since(&self, history: &[Said]) -> Vec<Said> {
        let fresh =
            |said: &&Said| said.made(|_uuid, at, _body| self.through.as_ref().is_none_or(|through| at > through));
        history.iter().filter(fresh).cloned().collect()
    }

    pub fn among(picked: Vec<Said>, fresh: &[Said]) -> Vec<Said> {
        let named: BTreeSet<Uuid> = picked.iter().map(|said| said.made(|uuid, _at, _body| uuid.clone())).collect();
        let unfiled = fresh.iter().filter(|said| said.made(|uuid, _at, _body| named.contains(uuid).not())).cloned();
        let mut read: Vec<Said> = picked.into_iter().chain(unfiled).collect();
        read.sort_by_key(|said| said.made(|_uuid, at, _body| at.clone()));
        read
    }

    pub fn picked(&self, reply: &Reply, history: &[Said]) -> Option<Picks> {
        let listed: Vec<NodeId> = reply.listed().ignoring(Ignored::Unpicked)?;
        let reached: Vec<NodeId> = listed.into_iter().flat_map(|id| self.under(id)).collect();
        let mut distinct: Vec<&Node> = reached
            .iter()
            .enumerate()
            .filter(|(at, id)| !reached.iter().take(*at).any(|earlier| earlier == *id))
            .filter_map(|(_at, id)| self.node(*id))
            .collect();
        distinct.sort_by_key(|node| node.level);
        let filed: BTreeSet<&Uuid> = distinct.iter().flat_map(|node| node.quotes.iter()).collect();
        let said = history.iter().filter(|said| said.made(|uuid, _at, _body| filed.contains(uuid))).cloned().collect();
        Some(Picks { said, shelves: distinct.into_iter().map(Node::shelf).collect() })
    }

    pub fn census(&self) -> Census {
        let ideals = Count::of(self.nodes.iter().filter(|node| node.level == Level::Ideal));
        Census { ideals, nodes: Count::of(&self.nodes) }
    }

    pub fn planted(&self) -> Option<&Node> {
        self.nodes.first()
    }

    pub fn filed(&self) -> BTreeSet<&Uuid> {
        self.nodes.iter().flat_map(|node| node.quotes.iter()).collect()
    }

    pub fn summits(&self, history: &[Said]) -> Text {
        let mut tops: Vec<&Node> =
            self.nodes.iter().filter(|node| matches!(node.level, Level::Ideal | Level::High)).collect();
        tops.sort_by_key(|node| node.level);
        let lines = tops.into_iter().map(|node| {
            let below = self.under(node.id);
            let nodes = below.iter().filter_map(|id| self.node(*id));
            let under: BTreeSet<&Uuid> = nodes.flat_map(|each| &each.quotes).collect();
            let newest = history
                .iter()
                .filter(|said| said.made(|uuid, _at, _body| under.contains(uuid)))
                .max_by_key(|said| said.made(|_uuid, at, _body| at.clone()));
            newest.map_or_else(
                || Text::told(&Summit::Uncited(node)),
                |said| {
                    said.made(|uuid, at, _body| {
                        let (short, day) = (Cited::short(uuid), Cited::day(at));
                        Text::told(&Summit::Cited { node, short, day })
                    })
                },
            )
        });
        Joint::Lines.joining(lines)
    }

    fn under(&self, id: NodeId) -> Vec<NodeId> {
        let below = |above: &Vec<NodeId>| -> Option<Vec<NodeId>> {
            let children = self
                .nodes
                .iter()
                .filter(|node| above.iter().any(|parent| node.under == Some(*parent) && node.id != *parent));
            let next: Vec<NodeId> = children.map(|node| node.id).collect();
            next.first().map(|_first| next.clone())
        };
        let generations = iter::successors(self.node(id).map(|node| vec![node.id]), below).take(self.nodes.len());
        generations.flatten().collect()
    }

    fn outline(&self) -> Vec<Outlined> {
        self.nodes.iter().map(Node::outlined).collect()
    }

    fn node(&self, id: NodeId) -> Option<&Node> {
        self.nodes.iter().find(|node| node.id == id)
    }

    fn grafted(self, grown: Grown, messages: &[Said]) -> Tree {
        let numbered: BTreeMap<Count, &Said> = Ordinal::every().map(Count::from).zip(messages).collect();
        let named = grown.quotes.iter().filter_map(|n| numbered.get(n));
        let quotes: Vec<Uuid> = named.map(|said| said.made(|uuid, _at, _body| uuid.clone())).collect();
        let nodes = if let Some(known) = self.node(grown.id).map(|node| node.id) {
            self.nodes.into_iter().map(|node| node.gained(known, &quotes)).collect()
        } else {
            let under = grown.under.filter(|parent| self.node(*parent).is_some());
            let node = Node { id: grown.id, level: grown.level, under, label: grown.label, quotes };
            self.nodes.into_iter().chain([node]).collect()
        };
        Tree { nodes, ..self }
    }
}

impl<'said> Stepping for Grafting<'said> {
    type Item = Grown;

    fn stepped(self, grown: Grown) -> Grafting<'said> {
        Grafting { tree: self.tree.grafted(grown, self.messages), messages: self.messages }
    }
}

impl Picks {
    pub fn none() -> Picks {
        Picks { said: Vec::new(), shelves: Vec::new() }
    }
}

impl Planted {
    pub fn seeded() -> Planted {
        Planted { tree: Tree::default(), unread: Unread::default() }
    }

    pub fn building(&self, slice: &[Said], scratch: &Place) -> Long {
        match self.tree.planted() {
            Some(_root) => self.tree.slicing(slice, scratch),
            None => Tree::building(slice, scratch),
        }
    }

    pub fn grown(&self, heard: &Result<Reply, Unanswered<Unreplied>>, messages: &[Said]) -> Option<Tree> {
        let growth = heard.as_ref().ignoring(Ignored::Unreplied).and_then(Growth::heard)?;
        Some(self.tree.clone().grown(growth, messages))
    }

    #[must_use]
    pub fn kept(self, heard: Result<Reply, Unanswered<Unreplied>>, grown: Option<Tree>) -> Planted {
        let Planted { tree, unread: earlier } = self;
        let unread = earlier.joined(Unread::heard(heard, grown.as_ref()));
        Planted { tree: grown.unwrap_or(tree), unread }
    }

    pub fn made<Held>(self, built: impl FnOnce(Tree, Unread) -> Held) -> Held {
        built(self.tree, self.unread)
    }
}

impl Node {
    fn gained(self, id: NodeId, quotes: &[Uuid]) -> Node {
        let fresh: Vec<Uuid> =
            quotes.iter().filter(|uuid| self.id == id && self.quotes.contains(uuid).not()).cloned().collect();
        Node { quotes: self.quotes.into_iter().chain(fresh).collect(), ..self }
    }

    fn shelf(&self) -> Shelf {
        Shelf::new(Heading::new(Text::told(self)), self.quotes.clone())
    }

    fn outlined(&self) -> Outlined {
        Outlined { id: self.id, level: self.level, under: self.under, label: self.label.clone() }
    }
}
