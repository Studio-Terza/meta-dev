use file_ports::Text;
use invariants::Ignoring;
use json_ports::{Encode, Json};
use transcript_ports::Body;

use crate::cli::request::ignored::Ignored;

#[derive(derive_more::Display, Clone, Copy, Debug)]
pub enum Task {
    #[display(
        "Below is a JSON list of earlier messages from the owner, each with its uuid, its timestamp, its body and, \
         when it replied to the lead, the lead's message it answered.\nList every passage that bears on the message: \
         an earlier answer to anything it asks, a decision, rule, preference or instruction it should follow, or the \
         next step the owner set. A missed passage costs far more than an extra one, so when unsure, include \
         it.\nReply with JSON only, no prose and no code fence: a list of {{\"uuid\": the full uuid of the message, \
         \"quote\": an excerpt of its body copied exactly, character for character, one or two sentences}}. Reply [] \
         if none bear on it."
    )]
    Selecting,
    #[display(
        "Below, as JSON lines, are excerpts of the owner's earlier messages that a search showed the agent beside its \
         message.\nJudge each excerpt on its own: does it bear on the message, as an earlier answer to anything it \
         asks, a decision, rule, preference or instruction it should follow, or the next step the owner set?\nReply \
         with JSON only, no prose and no code fence: the list of the uuids of the excerpts that bear on it, such as \
         [\"uuid\"]. Reply [] if none do."
    )]
    Judging,
    #[display(
        "Below is a JSON list of every message the owner has written to their AI agents, in time order, each with its \
         number n and its body.\nBuild one tree of the owner's rulings from them. A ruling is a decision, rule, \
         preference, instruction or answer that later work should follow; chatter, thanks and one-off replies are not \
         rulings. Each node is one ruling and lists the number of every message that states or restates it, so the \
         restatements of one ruling collapse into one node. A message stating several rulings is listed in each of \
         their nodes. The levels are:\n- ideal: a standing ruling that applies to all work, broadly and for good. \
         Keep these to the short list an agent should always carry.\n- high: a project or broad area of work, holding \
         the rulings that govern it as a whole.\n- feature: a spec detail or feature within a high node, named as \
         project#Dn when the messages name the detail, holding the rulings about it as a whole.\n- impl: one ruling \
         about how a feature is built, under its feature.\nReply with JSON only, no prose and no code fence: a list \
         of nodes, each {{\"id\": a number, \"level\": \"ideal\", \"high\", \"feature\" or \"impl\", \"under\": the \
         id of its parent or null, \"label\": a few words naming it, for finding it, \"quotes\": [message numbers]}}. \
         Ideals and high nodes have under null, a feature is under a high node, and an impl is under a feature. Every \
         message that states a ruling is in some node's quotes."
    )]
    Building,
    #[display(
        "Below is JSON holding a tree of the owner's rulings, each node with its id, level, parent and label, and the \
         owner's new messages, each with its number n and its body.\nFile each new message that states a ruling: a \
         decision, rule, preference, instruction or answer that later work should follow. A message restating or \
         refining a node's ruling goes into that node; a message stating a new ruling makes a new node, under the \
         node it belongs to, with an id above every id in the tree. Levels are ideal (standing, for all work), high \
         (a project or broad area), feature (a spec detail or feature, under a high node) and impl (how a feature is \
         built, under its feature). Chatter, thanks and one-off replies are filed nowhere.\nReply with JSON only, no \
         prose and no code fence: a list of the nodes that gain messages, each {{\"id\", \"level\", \"under\", \
         \"label\", \"quotes\": [new message numbers]}}, giving an existing node's level, parent and label as they \
         are. Reply [] if no new message states a ruling."
    )]
    Attaching,
    #[display(
        "Below is a JSON tree of the owner's earlier rulings, each node with its id, level (ideal, high, feature or \
         impl), parent and label.\nList the nodes whose rulings bear on the message above: an earlier answer to \
         anything it asks, or a decision, rule, preference or instruction that governs what it says it did or will \
         do. Prefer the deepest node that bears on it over its parent, and list at most eight, most bearing \
         first.\nReply with JSON only, no prose and no code fence: a list of node ids, such as [12, 3]. Reply [] if \
         none bear on it."
    )]
    Searching,
}

#[derive(derive_more::Display, Debug)]
#[display("{task}\n\n{listed}")]
pub struct Asking {
    task: Task,
    listed: Text,
}

#[derive(derive_more::Display, Debug)]
#[display("An AI agent just ended its turn with this message to its owner:\n{said}\n\n{asking}")]
pub struct Stopped<'said> {
    pub said: &'said Body,
    pub asking: Asking,
}

impl Task {
    pub fn over(self, listed: &(impl Encode + ?Sized)) -> Asking {
        let json = Json::Compact.written(listed).ignoring(Ignored::Unencoded).unwrap_or_default();
        Asking { task: self, listed: json }
    }
}

impl Asking {
    pub fn judging(excerpts: Text) -> Asking {
        Asking { task: Task::Judging, listed: excerpts }
    }
}
