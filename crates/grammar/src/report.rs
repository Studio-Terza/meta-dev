use file_ports::Text;
use invariants::Ignoring;
use json_derive::Foreign;
use logos::Logos;
use number_ports::Ordinal;

use crate::{Grammar, Unlexed, Unread, Whole};

#[derive(Logos, Clone, Debug, PartialEq, Eq)]
enum Branched {
    #[regex("[a-z0-9][a-z0-9-]*(/[a-z0-9][a-z0-9-]*)+", |lexer| Text::from(lexer.slice()))]
    Branch(Text),
}

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Linked {
    #[regex("/job/[0-9]+", |lexer| lexer.slice().get(5..).and_then(|number| number.parse::<Ordinal>().ignoring(Unlexed::OutOfRange)))]
    Job(Ordinal),
    #[regex("[^/]+")]
    Text,
    #[token("/")]
    Slash,
}

#[derive(Foreign, derive_more::Display, Clone, Debug, PartialEq, Eq)]
pub struct BranchName(Text);

#[derive(Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub struct JobLink(Ordinal);

impl Grammar for BranchName {
    type Unread = Unread;

    fn parsed(text: &Text) -> Result<BranchName, Unread> {
        Whole::exactly(text).map(|[Branched::Branch(branch)]| BranchName(branch)).ok_or(Unread)
    }
}

impl Grammar for JobLink {
    type Unread = Unread;

    fn parsed(text: &Text) -> Result<JobLink, Unread> {
        Linked::lexer(text.as_ref())
            .filter_map(|linked| linked.ignoring(Unlexed::NotThisGrammar))
            .filter_map(|linked| match linked {
                Linked::Job(job) => Some(JobLink(job)),
                Linked::Text | Linked::Slash => None,
            })
            .last()
            .ok_or(Unread)
    }
}

impl JobLink {
    pub fn made<Held>(self, built: impl FnOnce(Ordinal) -> Held) -> Held {
        built(self.0)
    }
}
