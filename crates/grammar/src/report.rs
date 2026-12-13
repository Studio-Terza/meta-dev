use std::fmt;
use std::num::NonZeroU64;

use invariants::Ignoring;
use json_derive::Foreign;
use logos::Logos;

use crate::{Grammar, Unlexed, Unread, Whole};

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Branched<'text> {
    #[regex("[a-z0-9][a-z0-9-]*(/[a-z0-9][a-z0-9-]*)+", |lexer| lexer.slice())]
    Branch(&'text str),
}

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Linked {
    #[regex("/job/[0-9]+", |lexer| lexer.slice().get(5..).and_then(Linked::numbered))]
    Job(NonZeroU64),
    #[regex("[^/]+")]
    Text,
    #[token("/")]
    Slash,
}

#[derive(Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub struct BranchName<'text>(&'text str);

#[derive(Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub struct JobLink(NonZeroU64);

impl<'text> Grammar<'text> for BranchName<'text> {
    type Unread = Unread;

    fn parsed(text: &'text str) -> Result<BranchName<'text>, Unread> {
        Whole::exactly(text).map(|[Branched::Branch(branch)]: [Branched<'text>; 1]| BranchName(branch)).ok_or(Unread)
    }
}

impl fmt::Display for BranchName<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.0)
    }
}

impl Linked {
    fn numbered(digits: &str) -> Option<NonZeroU64> {
        digits.parse::<NonZeroU64>().ignoring(Unlexed::OutOfRange)
    }
}

impl Grammar<'_> for JobLink {
    type Unread = Unread;

    fn parsed(text: &str) -> Result<JobLink, Unread> {
        Linked::lexer(text)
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
    pub fn made<Held>(self, built: impl FnOnce(NonZeroU64) -> Held) -> Held {
        built(self.0)
    }
}
