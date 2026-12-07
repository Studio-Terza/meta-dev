pub mod consolidation;

use std::collections::BTreeSet;
use std::ops::Not;

use design_messages::{Cited, Said};
use json_ports::{Encode, Json};
use newtype::{Deserialize, Newtype, Ours, Serialize, Wrapping};
use transcript_ports::{Body, Instant, Uuid};

use claude_ports::{Long, Model, Prompt, Reply, Unreplied};
use console_ports::Shown;
use dispatch_ports::Unanswered;
use file_ports::Text;
use machine::Refusal;

use super::super::answers::{Heading, Moment, Overruling, Replied, Shelf, Unread};
use crate::cli::Count;
use crate::cli::request::Place;
use crate::cli::request::ignored::Ignored;
use invariants::Ignoring;

#[derive(Newtype, Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct NodeId(u32);

#[derive(Newtype, Deserialize, Serialize, Clone, Debug, PartialEq, Eq)]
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

#[derive(
    Ours,
    Clone,
    Copy,
    Debug,
    Default,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    serde::Serialize,
    serde::Deserialize,
    strum::AsRefStr,
)]
#[serde(rename_all = "lowercase")]
pub enum Standing {
    #[default]
    #[strum(serialize = "")]
    Live,
    #[strum(serialize = " (done)")]
    Done,
}

#[derive(Ours, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Node {
    id: NodeId,
    level: Level,
    under: Option<NodeId>,
    label: Label,
    quotes: Vec<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    settled: Option<Count>,
    #[serde(default)]
    standing: Standing,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    governs: Vec<NodeId>,
}

#[derive(Ours, Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Tree {
    through: Option<Instant>,
    nodes: Vec<Node>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    overruled: Vec<Overruling>,
}

#[derive(Debug)]
pub struct Picks {
    pub said: Vec<Said>,
    pub shelves: Vec<Shelf>,
    pub overruled: Vec<Overruling>,
}

#[derive(Clone, Copy, Debug)]
struct Placing {
    level: Level,
    under: Option<NodeId>,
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
pub struct Number(usize);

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
    #[strum(
        serialize = "Below is JSON holding one part of a tree of the owner's rulings: a parent node and its children \
                     (the top-level nodes when there is no parent), each with its id, level, parent, label, standing \
                     and the owner's messages filed in it, numbered n; then every ideal and every high node by id and \
                     label, and the spec details whose work has merged.\nConsolidate this part so each node holds one \
                     ruling at the depth its complexity needs. Propose only the operations the part needs:\n- \
                     {\"op\": \"merge\", \"into\": id, \"from\": [ids]}: nodes stating one ruling become one; the \
                     merged nodes' messages and children move into it.\n- {\"op\": \"split\", \"node\": id, \"into\": \
                     [{\"label\": a few words, \"quotes\": [n]}]}: a node holding several rulings gets a child per \
                     ruling, taking the messages that state it; the node keeps at least one message.\n- {\"op\": \
                     \"move\", \"node\": id, \"under\": id or null}: a node filed under the wrong parent moves, under \
                     any node here or any high node.\n- {\"op\": \"link\", \"ideal\": id, \"governs\": [ids]}: an \
                     ideal governs these plans and features.\n- {\"op\": \"supersede\", \"older\": n, \"newer\": n}: a \
                     later message overrides an earlier one.\n- {\"op\": \"done\", \"node\": id}: the node's work is a \
                     merged spec detail.\nReply with JSON only, no prose and no code fence: a list of operations. \
                     Reply [] if the part needs none."
    )]
    Consolidating,
    #[strum(
        serialize = "Below is JSON holding a tree of the owner's rulings, each node with its id, level, parent and \
                     label, and moves proposed between its high-level nodes.\nPlace each proposed node where it \
                     belongs in the whole tree: move it, or merge it into a node stating the same ruling.\nReply with \
                     JSON only, no prose and no code fence: a list of operations, each {\"op\": \"move\", \"node\": \
                     id, \"under\": id or null} or {\"op\": \"merge\", \"into\": id, \"from\": [ids]}. Reply [] to \
                     leave them where they are."
    )]
    Placing,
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
        let grown = Replied::new(reply).listed::<Grown>()?;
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

    pub fn among(picked: Vec<Said>, fresh: &[Said]) -> Vec<Said> {
        let named: BTreeSet<Uuid> = picked.iter().map(AsRef::<Uuid>::as_ref).cloned().collect();
        let unfiled = fresh.iter().filter(|said| named.contains(AsRef::<Uuid>::as_ref(*said)).not()).cloned();
        let mut read: Vec<Said> = picked.into_iter().chain(unfiled).collect();
        read.sort_by(|left, right| AsRef::<Instant>::as_ref(left).cmp(AsRef::<Instant>::as_ref(right)));
        read
    }

    pub fn picked(&self, reply: &Reply, history: &[Said]) -> Option<Picks> {
        let listed = Replied::new(reply).listed::<NodeId>()?;
        let reached = listed.iter().flat_map(|id| self.subtree(*id));
        let lineage: BTreeSet<NodeId> = listed.iter().flat_map(|id| self.lineage(*id)).collect();
        let governing = self.nodes.iter().filter(|node| node.governs.iter().any(|ruled| lineage.contains(ruled)));
        let mut distinct: Vec<&Node> = reached.chain(governing).fold(Vec::<&Node>::new(), |kept, node| {
            let known = kept.iter().any(|each| each.id == node.id);
            let fresh = known.not().then_some(node);
            kept.into_iter().chain(fresh).collect()
        });
        distinct.sort_by_key(|node| (node.standing, node.level));
        let shown: BTreeSet<&Uuid> = distinct.iter().flat_map(|node| node.quotes.iter()).collect();
        let overruled: Vec<Overruling> =
            self.overruled.iter().filter(|overruling| shown.contains(&overruling.older)).cloned().collect();
        let newer = overruled.iter().map(|overruling| &overruling.newer);
        let filed: BTreeSet<&Uuid> = shown.iter().copied().chain(newer).collect();
        let said = history.iter().filter(|said| filed.contains(AsRef::<Uuid>::as_ref(*said))).cloned().collect();
        Some(Picks { said, shelves: distinct.into_iter().map(Node::shelf).collect(), overruled })
    }

    fn lineage(&self, id: NodeId) -> Vec<NodeId> {
        let up = |at: &NodeId| self.node(*at).and_then(|node| node.under);
        std::iter::successors(Some(id), up).take(self.nodes.len()).collect()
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
        Shown::said(tops.into_iter().fold(String::new(), |shown, node| {
            let under: BTreeSet<&Uuid> = self.subtree(node.id).into_iter().flat_map(|each| &each.quotes).collect();
            let newest = history
                .iter()
                .filter(|said| under.contains(AsRef::<Uuid>::as_ref(*said)))
                .max_by(|left, right| AsRef::<Instant>::as_ref(*left).cmp(AsRef::<Instant>::as_ref(*right)));
            let cited = newest.map_or_else(String::new, |said| {
                let (uuid, at): (&Uuid, &Instant) = (said.as_ref(), said.as_ref());
                format!(" ({}, {})", Cited::short(uuid), Cited::day(at))
            });
            format!("{shown}- {}: {}{cited}\n", node.level.as_ref(), node.label.inner())
        }))
    }

    fn subtree(&self, id: NodeId) -> Vec<&Node> {
        let below = |above: &Vec<&Node>| -> Option<Vec<&Node>> {
            let next: Vec<&Node> = self
                .nodes
                .iter()
                .filter(|node| above.iter().any(|parent| node.under == Some(parent.id) && node.id != parent.id))
                .collect();
            next.first().map(|_first| next.clone())
        };
        let generations = std::iter::successors(self.node(id).map(|node| vec![node]), below).take(self.nodes.len());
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
        let quotes: Vec<Uuid> = named.map(|said| AsRef::<Uuid>::as_ref(said).clone()).collect();
        let nodes = if let Some(known) = self.node(grown.id).map(|node| node.id) {
            self.nodes.into_iter().map(|node| node.gained(known, &quotes)).collect()
        } else {
            let under = grown.under.filter(|parent| self.node(*parent).is_some());
            let node = Node::fresh(grown.id, Placing { level: grown.level, under }, grown.label, quotes);
            self.nodes.into_iter().chain([node]).collect()
        };
        Tree { nodes, ..self }
    }
}

impl Picks {
    pub fn none() -> Picks {
        Picks { said: Vec::new(), shelves: Vec::new(), overruled: Vec::new() }
    }
}

impl Planted {
    pub fn of(tree: Tree, heard: Result<Reply, Unanswered<Unreplied>>, messages: &[Said]) -> Planted {
        let grown = heard.as_ref().ignoring(Ignored::Unreplied).and_then(|reply| tree.clone().grown(reply, messages));
        let unread = Unread::none().counted(heard, grown.as_ref());
        Planted { tree: grown.unwrap_or(tree), unread }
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

    fn fresh(id: NodeId, placing: Placing, label: Label, quotes: Vec<Uuid>) -> Node {
        let Placing { level, under } = placing;
        Node { id, level, under, label, quotes, settled: None, standing: Standing::Live, governs: Vec::new() }
    }

    fn shelf(&self) -> Shelf {
        let heading =
            Heading::new(format!("{}: {}{}", self.level.as_ref(), self.label.inner(), self.standing.as_ref()));
        Shelf::new(heading, self.quotes.clone())
    }

    fn outlined(&self) -> Outlined {
        Outlined { id: self.id, level: self.level, under: self.under, label: self.label.clone() }
    }
}
