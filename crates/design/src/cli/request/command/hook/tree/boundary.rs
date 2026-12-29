use design_messages::{Entry, Messages, Number, Said, Through};
use json_derive::{Ours, Shaped};
use json_ports::{Encode, Json, JsonFailure};
use newtype::{Newtype, Wrapping};
use newtype_derive::{Deserialize, Newtype, Serialize};

use claude_ports::{Listed, Long, Model, Prompt, Unreplied};
use console_ports::Shown;
use dispatch_ports::Unanswered;
use file_ports::Text;
use machine::{Refusal, Write};
use pipeline::{Measure, Stepping, Walk};

use super::super::answers::{Answers, Asked, Heading, Shelf, Unread};
use super::super::plot::Plot;
use crate::cli::Count;
use crate::cli::request::ignored::Ignored;
use invariants::Ignoring;

#[derive(Newtype, Deserialize, Shaped, Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct NodeId(u32);

#[derive(Newtype, Deserialize, Shaped, Serialize, Clone, Debug, PartialEq, Eq)]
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
    strum::AsRefStr,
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
    quotes: Messages,
}

#[derive(Ours, Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Tree {
    #[serde(default)]
    through: Through,
    nodes: Vec<Node>,
}

#[derive(Debug, Default)]
pub struct Picks(Vec<Shelf>);

#[derive(Shaped, serde::Deserialize, Clone, Debug)]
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
                     one ruling about how a feature is built, under its feature.\nIdeals and high nodes are under \
                     nothing, a feature is under a high node, and an impl is under a feature. A label is a few words \
                     naming the node, for finding it. Every message that states a ruling is quoted, by its number, in \
                     some node."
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
                     its feature). Chatter, thanks and one-off replies are filed nowhere.\nList only the nodes that \
                     gain messages, each quoting its new messages by their numbers, and give an existing node's \
                     level, parent and label as they are."
    )]
    Attaching,
    #[strum(
        serialize = "Below is a JSON tree of the owner's earlier rulings, each node with its id, level (ideal, high, \
                     feature or impl), parent and label.\nList the nodes whose rulings bear on the message above: an \
                     earlier answer to anything it asks, or a decision, rule, preference or instruction that governs \
                     what it says it did or will do. Prefer the deepest node that bears on it over its parent, and \
                     list at most eight, most bearing first."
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

impl Tree {
    pub fn building(history: &[Said], plot: &Plot) -> Long<Ruling> {
        plot.long(&Task::Building.said(&Entry::numbered(history)).read(), Model::Sonnet)
    }

    pub fn slicing(&self, slice: &[Said], plot: &Plot) -> Long<Ruling> {
        let attaching = Attaching { tree: self.outline(), messages: Entry::numbered(slice) };
        plot.long(&Task::Attaching.said(&attaching).read(), Model::Sonnet)
    }

    pub fn attaching(&self, messages: &[Said], plot: &Plot) -> Prompt<Ruling> {
        let attaching = Attaching { tree: self.outline(), messages: Entry::numbered(messages) };
        plot.prompt(&Task::Attaching.said(&attaching).read(), Model::Haiku)
    }

    pub fn searching(&self, asked: &Asked, plot: &Plot) -> Prompt<NodeId> {
        plot.prompt(&format_args!("{asked}\n\n{}", Task::Searching.said(&self.outline()).read()), Model::Haiku)
    }

    #[must_use]
    pub fn grown(self, listed: Listed<Ruling>, messages: &[Said]) -> Tree {
        let through = self.through.clone().filing(messages);
        let tree = Walk::stepped(Grafting { tree: self, messages }, listed).tree;
        Tree { through, ..tree }
    }

    pub fn read(planted: Result<Text, Refusal>) -> Option<Tree> {
        let text = planted.ignoring(Ignored::Unplanted)?;
        Json::read::<Tree>(text.read()).ignoring(Ignored::Unplanted)
    }

    pub fn since(&self, history: &[Said]) -> Vec<Said> {
        self.through.since(history)
    }

    pub fn picked(&self, listed: Listed<NodeId>) -> Picks {
        let reached: Vec<&Node> = listed.into_iter().flat_map(|id| Node::beneath(&self.nodes, id)).collect();
        let mut distinct: Vec<&Node> = reached
            .iter()
            .enumerate()
            .filter(|(at, node)| reached.iter().take(*at).all(|earlier| earlier.id != node.id))
            .map(|(_at, node)| *node)
            .collect();
        distinct.sort_by_key(|node| node.level);
        Picks(distinct.into_iter().map(Node::shelf).collect())
    }

    pub fn census(&self) -> Census {
        let ideals = self.nodes.iter().filter(|node| node.level == Level::Ideal).count();
        Census { ideals: Count::new(ideals), nodes: Count::new(self.nodes.len()) }
    }

    pub fn planted(&self) -> Option<&Tree> {
        self.nodes.first().map(|_root| self)
    }

    pub fn filed(&self) -> Messages {
        self.nodes.iter().map(|node| node.quotes.clone()).collect()
    }

    pub fn summits(&self, history: &[Said]) -> Shown {
        let mut tops: Vec<&Node> =
            self.nodes.iter().filter(|node| matches!(node.level, Level::Ideal | Level::High)).collect();
        tops.sort_by_key(|node| node.level);
        let lines: Vec<String> = tops
            .into_iter()
            .map(|node| {
                let beneath = Node::beneath(&self.nodes, node.id);
                let under: Messages = beneath.into_iter().map(|each| each.quotes.clone()).collect();
                let newest = under.among(history).into_iter().max();
                let cited = newest.map_or_else(String::new, |said| format!(" ({})", said.dated()));
                format!("- {}: {}{cited}\n", node.level.as_ref(), node.label.inner())
            })
            .collect();
        Shown::said(lines.concat())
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
    pub fn among(&self, history: &[Said], fresh: &[Said]) -> Vec<Said> {
        let filed = Shelf::filed(&self.0);
        let mut read: Vec<Said> = filed.among(history).into_iter().chain(filed.beyond(fresh)).collect();
        read.sort();
        read
    }

    pub fn shelving(self, answers: Answers, searching: Unread) -> Answers {
        answers.shelved(self.0, searching)
    }
}

impl Planted {
    pub fn seeded() -> Planted {
        Planted { tree: Tree::default(), unread: Unread::default() }
    }

    pub fn building(&self, slice: &[Said], plot: &Plot) -> Long<Ruling> {
        match self.tree.planted() {
            Some(_root) => self.tree.slicing(slice, plot),
            None => Tree::building(slice, plot),
        }
    }

    #[must_use]
    pub fn kept(self, heard: Result<Listed<Ruling>, Unanswered<Unreplied>>, messages: &[Said]) -> Planted {
        let unread = self.unread.joined(Unread::heard(&heard));
        match heard.ignoring(Ignored::Unreplied) {
            Some(listed) => Planted { tree: self.tree.grown(listed, messages), unread },
            None => Planted { unread, ..self },
        }
    }

    pub fn whole(&self) -> Option<&Planted> {
        (self.unread == Unread::default()).then_some(self)
    }

    pub fn census(&self) -> Census {
        self.tree.census()
    }

    pub fn written(&self, plot: &Plot) -> Result<Write, JsonFailure> {
        plot.written(&self.tree)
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
        std::iter::successors(root, below).take(nodes.len()).flatten().collect()
    }

    fn gained(self, id: NodeId, quotes: &Messages) -> Node {
        if self.id == id { Node { quotes: [self.quotes, quotes.clone()].into_iter().collect(), ..self } } else { self }
    }

    fn shelf(&self) -> Shelf {
        let heading = Heading::new(format!("{}: {}", self.level.as_ref(), self.label.inner()));
        Shelf::new(heading, self.quotes.clone())
    }

    fn outlined(&self) -> Outlined {
        Outlined { id: self.id, level: self.level, under: self.under, label: self.label.clone() }
    }
}
