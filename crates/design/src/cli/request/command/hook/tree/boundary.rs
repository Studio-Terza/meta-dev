use std::collections::{BTreeMap, BTreeSet};
use std::ops::Not;

use design_messages::{Quote, Said};
use json_ports::{Encode, Json};
use newtype::{Deserialize, Newtype, Ours, Serialize, Wrapping};
use transcript_ports::{Body, Instant, Uuid};

use claude_ports::{Long, Model, Prompt, Reply};
use console_ports::Shown;
use file_ports::Text;
use machine::Refusal;

use super::super::answers::{Label, Level, Moment, Replied, Ruling, Unread};
use crate::cli::Count;
use crate::cli::request::Place;
use crate::cli::request::ignored::Ignored;
use invariants::Ignoring;

#[derive(Newtype, Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct NodeId(u32);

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

#[derive(Debug, serde::Deserialize)]
struct Grown {
    id: NodeId,
    level: Level,
    under: Option<NodeId>,
    label: Label,
    quotes: Vec<Number>,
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

#[derive(Clone, Copy, Debug)]
pub struct Census {
    pub ideals: Count,
    pub nodes: Count,
}

#[derive(Debug, Default)]
pub struct Picked {
    groups: Vec<Group>,
    filed: Vec<Said>,
}

#[derive(Debug)]
struct Group {
    level: Level,
    label: Label,
    filed: BTreeSet<Uuid>,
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
            .map(|(said, n)| Entry { n: Number(n), body: AsRef::<Body>::as_ref(said).clone() })
            .collect()
    }
}

impl Tree {
    const SHOWN: usize = 4;

    pub fn building(history: &[Said], scratch: &Place) -> Long {
        Long::new(&Task::Building.said(&Entry::numbered(history)).read(), Model::Sonnet, scratch.inner())
    }

    pub fn attaching(&self, messages: &[Said], scratch: &Place) -> Prompt {
        let attaching = Attaching { tree: self.outline(), messages: Entry::numbered(messages) };
        Prompt::new(&Task::Attaching.said(&attaching).read(), Model::Haiku, scratch.inner())
    }

    pub fn searching(&self, said: &Body, moment: Moment, scratch: &Place) -> Prompt {
        let opening: &'static str = moment.into();
        let asked = format!("{opening}\n{said}\n\n{}", Task::Searching.said(&self.outline()).read());
        Prompt::new(&asked, Model::Haiku, scratch.inner())
    }

    #[must_use]
    pub fn grown(self, reply: &Reply, messages: &[Said]) -> Option<Tree> {
        let grown = Replied::new(reply).nested().listed::<Grown>()?;
        let last = messages.last().map(|said| AsRef::<Instant>::as_ref(said).clone());
        let through = self.through.clone().max(last);
        let tree = grown.into_iter().fold(self, |tree, each| tree.grafted(each, messages));
        Some(Tree { through, ..tree })
    }

    pub fn read(planted: Result<Text, Refusal>) -> Option<Tree> {
        let text = planted.ignoring(Ignored::Unplanted)?;
        Json::read::<Tree>(text.read()).ignoring(Ignored::Unplanted)
    }

    pub fn since(&self, history: &[Said]) -> Vec<Said> {
        let fresh =
            |said: &&Said| self.through.as_ref().is_none_or(|through| AsRef::<Instant>::as_ref(*said) > through);
        history.iter().filter(fresh).cloned().collect()
    }

    pub fn ruled(&self, reply: &Reply, history: &[Said]) -> Option<Vec<Ruling>> {
        let picked = Replied::new(reply).listed::<NodeId>()?;
        let said: BTreeMap<&Uuid, &Said> = history.iter().map(|said| (said.as_ref(), said)).collect();
        let mut named: BTreeSet<NodeId> = BTreeSet::new();
        let nodes = picked.into_iter().filter(|id| named.insert(*id)).filter_map(|id| self.node(id));
        let mut rulings: Vec<Ruling> = nodes.filter_map(|node| node.ruling(&said)).collect();
        rulings.sort_by_key(Ruling::level);
        Some(rulings)
    }

    pub fn picked(&self, reply: &Reply, history: &[Said]) -> Option<Picked> {
        let listed = Replied::new(reply).listed::<NodeId>()?;
        let mut named: BTreeSet<NodeId> = BTreeSet::new();
        let nodes = listed.into_iter().filter(|id| named.insert(*id)).filter_map(|id| self.node(id));
        let groups: Vec<Group> = nodes
            .map(|node| Group { level: node.level, label: node.label.clone(), filed: self.filed(node.id) })
            .collect();
        let every: BTreeSet<&Uuid> = groups.iter().flat_map(|group| group.filed.iter()).collect();
        let filed = history.iter().filter(|said| every.contains(AsRef::<Uuid>::as_ref(*said))).cloned().collect();
        Some(Picked { groups, filed })
    }

    fn filed(&self, id: NodeId) -> BTreeSet<Uuid> {
        let below = |above: &Vec<&Node>| -> Option<Vec<&Node>> {
            let next: Vec<&Node> = self
                .nodes
                .iter()
                .filter(|node| above.iter().any(|parent| node.under == Some(parent.id) && node.id != parent.id))
                .collect();
            next.first().map(|_first| next.clone())
        };
        let generations = std::iter::successors(self.node(id).map(|node| vec![node]), below).take(self.nodes.len());
        generations.flatten().flat_map(|node| node.quotes.iter().cloned()).collect()
    }

    pub fn census(&self) -> Census {
        let ideals = self.nodes.iter().filter(|node| node.level == Level::Ideal).count();
        Census { ideals: Count::new(ideals), nodes: Count::new(self.nodes.len()) }
    }

    pub fn planted(&self) -> Option<&Node> {
        self.nodes.first()
    }

    fn outline(&self) -> Vec<Outlined> {
        self.nodes.iter().map(Node::outlined).collect()
    }

    fn node(&self, id: NodeId) -> Option<&Node> {
        self.nodes.iter().find(|node| node.id == id)
    }

    fn grafted(self, grown: Grown, messages: &[Said]) -> Tree {
        let named = grown.quotes.iter().filter_map(|n| messages.get(n.0.checked_sub(1)?));
        let quotes: Vec<Uuid> = named.map(|said| AsRef::<Uuid>::as_ref(said).clone()).collect();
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

impl Picked {
    pub fn filed(&self) -> &[Said] {
        &self.filed
    }

    pub fn ruled(&self, picked: &[Quote]) -> Vec<Ruling> {
        let mut shown: BTreeSet<&Uuid> = BTreeSet::new();
        let mut rulings: Vec<Ruling> = self
            .groups
            .iter()
            .filter_map(|group| {
                let under = picked.iter().filter(|quote| group.filed.contains(AsRef::<Uuid>::as_ref(*quote)));
                let kept: Vec<Quote> =
                    under.filter(|quote| shown.insert(AsRef::<Uuid>::as_ref(*quote))).cloned().collect();
                kept.first()?;
                Some(Ruling::new(group.level, group.label.clone(), kept))
            })
            .collect();
        rulings.sort_by_key(Ruling::level);
        rulings
    }
}

impl Planted {
    pub fn of(read: [Option<Tree>; 1]) -> Planted {
        let unread = Unread::of(&read);
        let [tree] = read;
        Planted { tree: tree.unwrap_or_default(), unread }
    }

    pub fn kept(tree: Tree) -> Planted {
        Planted { tree, unread: Unread::of::<Tree>(&[]) }
    }

    pub fn attached(tree: Tree, reply: Option<&Reply>, messages: &[Said]) -> Planted {
        let grown = [reply.and_then(|heard| tree.clone().grown(heard, messages))];
        let unread = Unread::of(&grown);
        let [held] = grown;
        Planted { tree: held.unwrap_or(tree), unread }
    }

    pub fn tree(self) -> Tree {
        self.tree
    }

    pub fn unread(&self) -> Unread {
        self.unread
    }
}

impl Node {
    fn gained(mut self, id: NodeId, quotes: &[Uuid]) -> Node {
        let fresh: Vec<Uuid> =
            quotes.iter().filter(|uuid| self.id == id && self.quotes.contains(uuid).not()).cloned().collect();
        self.quotes.extend(fresh);
        self
    }

    fn outlined(&self) -> Outlined {
        Outlined { id: self.id, level: self.level, under: self.under, label: self.label.clone() }
    }

    fn ruling(&self, said: &BTreeMap<&Uuid, &Said>) -> Option<Ruling> {
        let mut found: Vec<&Said> = self.quotes.iter().filter_map(|uuid| said.get(&uuid).copied()).collect();
        found.sort_by_key(|shown| AsRef::<Instant>::as_ref(*shown));
        let latest = found.len().saturating_sub(Tree::SHOWN);
        let quotes: Vec<Quote> =
            found.get(latest..).unwrap_or_default().iter().filter_map(|shown| shown.opening()).collect();
        quotes.first()?;
        Some(Ruling::new(self.level, self.label.clone(), quotes))
    }
}
