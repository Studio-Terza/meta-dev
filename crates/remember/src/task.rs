use std::fmt;

use claude_ports::{Model, Prompt};
use console_ports::Shown;
use digest_ports::Digested;
use file_ports::Location;
use invariants::Ignoring;
use json_ports::{Decode, Encode, Json, Shaped};
use newtype::Enumerated;

use crate::ignored::Ignored;

#[derive(Clone, Copy, Debug, strum::Display, strum::VariantArray)]
pub enum Task {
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
    #[strum(
        serialize = "Below is a JSON list of earlier messages from the owner, each with its uuid, its timestamp, its \
                     body and, when it replied to the lead, the lead's message it answered.\nList every passage that \
                     bears on the message: an earlier answer to anything it asks, a decision, rule, preference or \
                     instruction it should follow, or the next step the owner set. A missed passage costs far more \
                     than an extra one, so when unsure, include it. Quote one or two sentences of the owner's \
                     message, copied exactly, character for character."
    )]
    Selecting,
}

#[derive(Debug)]
pub struct Stopped<'said, Words>(&'said Words);

impl Task {
    const MODEL: Model = Model::Haiku;

    pub fn digest() -> Digested {
        let texts = Task::VARIANTS.iter().map(|task| format!("{task}\n{}\n", Task::MODEL));
        Digested::of(texts.chain([String::from(Stopped::<Model>::ENDED)]).collect::<String>().as_bytes())
    }

    pub fn filing<Item: Decode + Shaped>(self, listed: &impl Encode, scratch: &Location) -> Prompt<Item> {
        Prompt::new(&self.said(listed), Task::MODEL, scratch)
    }

    pub fn about<Item: Decode + Shaped>(
        self,
        stopped: &impl fmt::Display,
        listed: &impl Encode,
        scratch: &Location,
    ) -> Prompt<Item> {
        Prompt::new(&format_args!("{}\n\n{}", Stopped(stopped), self.said(listed)), Task::MODEL, scratch)
    }

    fn said(self, listed: &impl Encode) -> Shown {
        let written = Json::Compact.written(listed).ignoring(Ignored::Unencoded);
        Shown::said(format_args!("{self}\n\n{}", written.map_or_default(|text| text.to_string())))
    }
}

impl<'said, Words> Stopped<'said, Words> {
    const ENDED: &'static str = "An AI agent just ended its turn with this message to its owner:";

    pub fn new(words: &'said Words) -> Stopped<'said, Words> {
        Stopped(words)
    }
}

impl<Words: fmt::Display> fmt::Display for Stopped<'_, Words> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}\n{}", Self::ENDED, self.0)
    }
}
