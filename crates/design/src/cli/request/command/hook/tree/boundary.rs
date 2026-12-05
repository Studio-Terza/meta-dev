use std::ops::Not;

use design_messages::{Quote, Said};
use json_ports::{Encode, Json};
use newtype::{Deserialize, Newtype, Ours, Serialize, Wrapping};
use transcript_ports::{Body, Instant, Uuid};

use claude_ports::{Long, Model, Prompt, Reply, Unreplied};
use console_ports::Shown;
use dispatch_ports::Unanswered;
use file_ports::Text;
use machine::Refusal;

use super::super::answers::{Moment, Replied, Unread};
use crate::cli::Count;
use crate::cli::request::Place;
use crate::cli::request::ignored::Ignored;
use invariants::Ignoring;

#[derive(Newtype, Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct NodeId(u32);

#[derive(Newtype, Deserialize, Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Label(String);

#[derive(Ours, Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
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
    quotes: Vec<Filed>,
}

#[derive(Ours, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Filed {
    uuid: Uuid,
    excerpt: Body,
}

#[derive(Debug, serde::Deserialize)]
struct Cited(Number, Body);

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
    quotes: Vec<Cited>,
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
                     it, for finding it, \"quotes\": a list of [n, passage], each a message's number and the passage \
                     of its body that states the ruling, copied exactly, character for character, one or two \
                     sentences}. Ideals and high nodes have under null, a feature is under a high node, and an impl \
                     is under a feature. Every message that states a ruling is in some node's quotes."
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
                     \"under\", \"label\", \"quotes\": a list of [n, passage], each a new message's number and the \
                     passage of its body that states the ruling, copied exactly, character for character, one or \
                     two sentences}, giving an existing node's level, parent and label as they are. Reply [] if no \
                     new message states a ruling."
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
        serialize = "Below is a JSON list of passages of the owner's earlier messages, each with its number n, its \
                     timestamp, its excerpt and, when it replied to the lead, the lead's message it answered.\nList \
                     the passages that bear on the message above: an earlier answer to anything it asks, a decision, \
                     rule, preference or instruction it should follow, or the next step the owner set. A missed \
                     passage costs far more than an extra one, so when unsure, include it.\nReply with JSON only, no \
                     prose and no code fence: a list of passage numbers, such as [3, 1]. Reply [] if none bear on it."
    )]
    Sifting,
}

#[derive(Ours, Debug, serde::Serialize)]
struct Candidate<'quote> {
    n: Number,
    #[serde(flatten)]
    quote: &'quote Quote,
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

    pub fn picked(reply: &Reply) -> Option<Vec<NodeId>> {
        Replied::new(reply).listed::<NodeId>()
    }

    pub fn sifting(said: &Body, moment: Moment, quotes: &[Quote], scratch: &Place) -> Option<Prompt> {
        let listed: Vec<Candidate<'_>> =
            quotes.iter().zip(1..).map(|(quote, n)| Candidate { n: Number(n), quote }).collect();
        let opening: &'static str = moment.into();
        let asked = format!("{opening}\n{said}\n\n{}", Task::Sifting.said(&listed).read());
        listed.first().map(|_first| Prompt::new(&asked, Model::Haiku, scratch.inner()))
    }

    pub fn sifted(reply: &Reply, quotes: &[Quote]) -> Option<Vec<Quote>> {
        let named = Replied::new(reply).listed::<Number>()?;
        Some(
            quotes
                .iter()
                .zip(1..)
                .filter(|(_quote, n)| named.contains(&Number(*n)))
                .map(|(quote, _n)| quote.clone())
                .collect(),
        )
    }

    pub fn added(&self, before: &Tree) -> Vec<NodeId> {
        self.nodes.iter().map(|node| node.id).filter(|id| before.node(*id).is_none()).collect()
    }

    pub fn quoted(&self, picked: &[NodeId], history: &[Said]) -> Vec<Quote> {
        let filed: Vec<&Filed> = picked.iter().flat_map(|id| self.filed(*id)).collect();
        let once = filed.iter().enumerate().filter(|(at, each)| filed.iter().take(*at).any(|seen| seen == *each).not());
        once.filter_map(|(_at, each)| history.iter().find_map(|said| said.quoted(&each.uuid, &each.excerpt))).collect()
    }

    pub fn census(&self) -> Census {
        let ideals = self.nodes.iter().filter(|node| node.level == Level::Ideal).count();
        Census { ideals: Count::new(ideals), nodes: Count::new(self.nodes.len()) }
    }

    pub fn planted(&self) -> Option<&Node> {
        self.nodes.first()
    }

    fn filed(&self, id: NodeId) -> Vec<&Filed> {
        let below = |above: &Vec<&Node>| -> Option<Vec<&Node>> {
            let next: Vec<&Node> = self
                .nodes
                .iter()
                .filter(|node| above.iter().any(|parent| node.under == Some(parent.id) && node.id != parent.id))
                .collect();
            next.first().map(|_first| next.clone())
        };
        let generations = std::iter::successors(self.node(id).map(|node| vec![node]), below).take(self.nodes.len());
        generations.flatten().flat_map(|node| node.quotes.iter()).collect()
    }

    fn outline(&self) -> Vec<Outlined> {
        self.nodes.iter().map(Node::outlined).collect()
    }

    fn node(&self, id: NodeId) -> Option<&Node> {
        self.nodes.iter().find(|node| node.id == id)
    }

    fn grafted(self, grown: Grown, messages: &[Said]) -> Tree {
        let quotes: Vec<Filed> = grown
            .quotes
            .iter()
            .filter_map(|Cited(n, passage)| {
                let said = messages.get(n.0.checked_sub(1)?)?;
                let uuid: &Uuid = said.as_ref();
                said.quoted(uuid, passage).map(|_quote| Filed { uuid: uuid.clone(), excerpt: passage.clone() })
            })
            .collect();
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
    fn gained(mut self, id: NodeId, quotes: &[Filed]) -> Node {
        let fresh: Vec<Filed> =
            quotes.iter().filter(|filed| self.id == id && self.quotes.contains(filed).not()).cloned().collect();
        self.quotes.extend(fresh);
        self
    }

    fn outlined(&self) -> Outlined {
        Outlined { id: self.id, level: self.level, under: self.under, label: self.label.clone() }
    }
}
