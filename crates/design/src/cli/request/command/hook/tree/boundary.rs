use std::collections::BTreeSet;
use std::iter;
use std::ops::Not;

use design_messages::{Cited, Said};
use json_derive::Ours;
use json_ports::{Encode, Json};
use newtype_derive::{Deserialize, Display, Newtype, Serialize};
use transcript_ports::{Body, Instant, Uuid};

use claude_ports::{Long, Model, Prompt, Reply, Unreplied};
use console_ports::Shown;
use dispatch_ports::Unanswered;
use file_ports::Text;
use machine::Refusal;
use pipeline::{Measure, Stepping, Walk};

use super::super::answers::{Asked, Heading, Replied, Shelf, Unread};
use crate::cli::Count;
use crate::cli::request::Place;
use crate::cli::request::ignored::Ignored;
use invariants::Ignoring;

#[derive(Newtype, Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct NodeId(u32);

#[derive(Newtype, Deserialize, Display, Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Label(String);

#[derive(
    Ours, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize, strum::AsRefStr,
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
    quotes: Vec<Number>,
}

#[derive(Debug)]
pub struct Growth(Vec<Grown>);

impl Growth {
    pub fn heard(reply: &Reply) -> Option<Growth> {
        Replied::new(reply).listed().map(Growth)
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

#[derive(Newtype, Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Number(usize);

#[derive(Ours, Debug, serde::Serialize)]
struct Entry {
    n: Number,
    body: Body,
}

#[derive(Ours, Debug, serde::Serialize)]
struct Attaching {
    tree: Vec<Outlined>,
    messages: Vec<Entry>,
}

#[derive(Ours, Clone, Copy, Debug, serde::Serialize)]
pub struct Census {
    ideals: Count,
    nodes: Count,
}

impl Census {
    pub fn shown(self) -> Shown {
        Shown::said(format!("planted {} rulings, {} of them ideals\n", self.nodes, self.ideals))
    }
}

#[derive(Debug)]
pub struct Planted {
    tree: Tree,
    unread: Unread,
}

#[derive(Clone, Copy, Debug, strum::IntoStaticStr)]
enum Task {
    #[strum(
        serialize = "Below is a JSON list of every message the owner has written to their AI agents, in time order, \
                     each with its number n and its body.\nBuild one tree of the owner's rulings from them. A ruling \
                     is a decision, rule, preference, instruction or answer that later work should follow; chatter, \
                     thanks and one-off replies are not rulings. Each node is one ruling and lists the number of \
                     every message that states or restates it, so the restatements of one ruling collapse into one \
                     node. A message stating several rulings is listed in each of their nodes. The levels are:\n- \
                     ideal: a standing ruling that applies to all work, broadly and for good. Keep these to the short \
                     list an agent should always carry.\n- high: a project or broad area of work, holding the rulings \
                     that govern it as a whole.\n- feature: a spec detail or feature within a high node, named as \
                     project#Dn when the messages name the detail, holding the rulings about it as a whole.\n- impl: \
                     one ruling about how a feature is built, under its feature.\nReply with JSON only, no prose and \
                     no code fence: a list of nodes, each {\"id\": a number, \"level\": \"ideal\", \"high\", \
                     \"feature\" or \"impl\", \"under\": the id of its parent or null, \"label\": a few words naming \
                     it, for finding it, \"quotes\": [message numbers]}. Ideals and high nodes have under null, a \
                     feature is under a high node, and an impl is under a feature. Every message that states a \
                     ruling is in some node's quotes."
    )]
    Building,
    #[strum(
        serialize = "Below is JSON holding a tree of the owner's rulings, each node with its id, level, parent and \
                     label, and the owner's new messages, each with its number n and its body.\nFile each new \
                     message that states a ruling: a decision, rule, preference, instruction or answer that later \
                     work should follow. A message restating or refining a node's ruling goes into that node; a \
                     message stating a new ruling makes a new node, under the node it belongs to, with an id above \
                     every id in the tree. Levels are ideal (standing, for all work), high (a project or broad area), \
                     feature (a spec detail or feature, under a high node) and impl (how a feature is built, under \
                     its feature). Chatter, thanks and one-off replies are filed nowhere.\nReply with JSON only, no \
                     prose and no code fence: a list of the nodes that gain messages, each {\"id\", \"level\", \
                     \"under\", \"label\", \"quotes\": [new message numbers]}, giving an existing node's level, \
                     parent and label as they are. Reply [] if no new message states a ruling."
    )]
    Attaching,
    #[strum(
        serialize = "Below is a JSON tree of the owner's earlier rulings, each node with its id, level (ideal, high, \
                     feature or impl), parent and label.\nList the nodes whose rulings bear on the message above: an \
                     earlier answer to anything it asks, or a decision, rule, preference or instruction that governs \
                     what it says it did or will do. Prefer the deepest node that bears on it over its parent, and \
                     list at most eight, most bearing first.\nReply with JSON only, no prose and no code fence: a \
                     list of node ids, such as [12, 3]. Reply [] if none bear on it."
    )]
    Searching,
}

impl Task {
    fn said(self, listed: &impl Encode) -> Shown {
        let json = Json::Compact.written(listed).ignoring(Ignored::Unencoded).unwrap_or_default();
        let asked: &'static str = self.into();
        Shown::said(format!("{asked}\n\n{json}"))
    }
}

impl Entry {
    fn numbered(messages: &[Said]) -> Vec<Entry> {
        messages
            .iter()
            .zip(1..)
            .map(|(said, n)| Entry { n: Number(n), body: said.made(|_uuid, _at, body| body.clone()) })
            .collect()
    }
}

impl Tree {
    pub fn building(history: &[Said], scratch: &Place) -> Long {
        let asked = Task::Building.said(&Entry::numbered(history));
        scratch.at(|at| Long::new(&asked.read(), Model::Sonnet, &at))
    }

    pub fn slicing(&self, slice: &[Said], scratch: &Place) -> Long {
        let attaching = Attaching { tree: self.outline(), messages: Entry::numbered(slice) };
        let asked = Task::Attaching.said(&attaching);
        scratch.at(|at| Long::new(&asked.read(), Model::Sonnet, &at))
    }

    pub fn attaching(&self, messages: &[Said], scratch: &Place) -> Prompt {
        let attaching = Attaching { tree: self.outline(), messages: Entry::numbered(messages) };
        let asked = Task::Attaching.said(&attaching);
        scratch.at(|at| Prompt::new(&asked.read(), Model::Haiku, &at))
    }

    pub fn searching(&self, said: &Body, scratch: &Place) -> Prompt {
        let asked = format!("{}\n{said}\n\n{}", Asked::STOPPED, Task::Searching.said(&self.outline()).read());
        scratch.at(|at| Prompt::new(&asked, Model::Haiku, &at))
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
        Json::read::<Tree>(text.read()).ignoring(Ignored::Unplanted)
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
        let listed = Replied::new(reply).listed::<NodeId>()?;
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
        let ideals = self.nodes.iter().filter(|node| node.level == Level::Ideal).count();
        Census { ideals: Count::new(ideals), nodes: Count::new(self.nodes.len()) }
    }

    pub fn planted(&self) -> Option<&Node> {
        self.nodes.first()
    }

    pub fn filed(&self) -> BTreeSet<&Uuid> {
        self.nodes.iter().flat_map(|node| node.quotes.iter()).collect()
    }

    pub fn summits(&self, history: &[Said]) -> Shown {
        let mut tops: Vec<&Node> =
            self.nodes.iter().filter(|node| matches!(node.level, Level::Ideal | Level::High)).collect();
        tops.sort_by_key(|node| node.level);
        let lines: Vec<String> = tops
            .into_iter()
            .map(|node| {
                let below = self.under(node.id);
                let nodes = below.iter().filter_map(|id| self.node(*id));
                let under: BTreeSet<&Uuid> = nodes.flat_map(|each| &each.quotes).collect();
                let newest = history
                    .iter()
                    .filter(|said| said.made(|uuid, _at, _body| under.contains(uuid)))
                    .max_by_key(|said| said.made(|_uuid, at, _body| at.clone()));
                let cited = newest.map_or_else(String::new, |said| {
                    said.made(|uuid, at, _body| format!(" ({}, {})", Cited::short(uuid), Cited::day(at)))
                });
                format!("- {}: {}{cited}\n", node.level.as_ref(), node.label)
            })
            .collect();
        Shown::said(lines.concat())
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
        let named = grown.quotes.iter().filter_map(|n| messages.get(n.0.checked_sub(1)?));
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
        let heading = Heading::new(format!("{}: {}", self.level.as_ref(), self.label));
        Shelf::new(heading, self.quotes.clone())
    }

    fn outlined(&self) -> Outlined {
        Outlined { id: self.id, level: self.level, under: self.under, label: self.label.clone() }
    }
}
