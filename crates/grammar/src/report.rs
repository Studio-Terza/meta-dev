use std::fmt;
use std::num::{NonZeroU32, NonZeroU64};

use invariants::Ignoring;
use logos::Logos;

use crate::detail::Cited;
use crate::{Grammar, Unlexed, Whole};

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
#[logos(skip r"[ \t\r\n]+")]
enum Piece<'text> {
    #[token("DONE", |_lexer| Word::Done)]
    #[token("BLOCKED", |_lexer| Word::Blocked)]
    Ended(Word),
    #[regex("#[0-9]+", |lexer| lexer.slice().get(1..).and_then(Piece::numbered))]
    Pull(NonZeroU32),
    #[regex("[a-z0-9][a-z0-9-]*(/[a-z0-9][a-z0-9-]*)+", |lexer| lexer.slice())]
    Branch(&'text str),
    #[regex("[0-9a-fA-F]{40}", |lexer| lexer.slice())]
    Head(&'text str),
    #[token("design", |_lexer| Blocker::Design)]
    #[token("question", |_lexer| Blocker::Question)]
    #[token("ci", |_lexer| Blocker::Infrastructure)]
    Blocker(Blocker),
    #[regex("[A-Za-z_][A-Za-z0-9_]*(::[A-Za-z_][A-Za-z0-9_]*)+", |lexer| lexer.slice())]
    Function(&'text str),
    #[regex("[a-z0-9-]+#D[0-9]+", |lexer| lexer.slice())]
    Detail(&'text str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Blocker {
    Design,
    Question,
    Infrastructure,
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

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
#[logos(skip r"[ \t]+")]
enum Logged {
    #[token("MISSED")]
    Missed,
    #[regex(r"[^ \t]+")]
    Word,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MissedMutant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended<'text> {
    Done,
    Blocked(Cause<'text>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Function<'text>(&'text str);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause<'text> {
    Design(Function<'text>),
    Question(Cited<'text>),
    Infrastructure,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Word {
    Done,
    Blocked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target<'text> {
    Pull(NonZeroU32),
    Branch(BranchName<'text>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BranchName<'text>(&'text str);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AgentReport<'text> {
    ended: Ended<'text>,
    target: Target<'text>,
    head: &'text str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JobLink(NonZeroU64);

impl<'text> Piece<'text> {
    fn numbered(digits: &str) -> Option<NonZeroU32> {
        digits.parse::<NonZeroU32>().ignoring(Unlexed::OutOfRange)
    }

    fn target(self) -> Option<Target<'text>> {
        match self {
            Piece::Pull(pull) => Some(Target::Pull(pull)),
            Piece::Branch(branch) => Some(Target::Branch(BranchName(branch))),
            Piece::Ended(_) | Piece::Head(_) | Piece::Blocker(_) | Piece::Function(_) | Piece::Detail(_) => None,
        }
    }

    fn ended(word: Word, rest: &[Piece<'text>]) -> Option<Ended<'text>> {
        match (word, rest) {
            (Word::Done, []) => Some(Ended::Done),
            (Word::Blocked, [Piece::Blocker(Blocker::Infrastructure)]) => Some(Ended::Blocked(Cause::Infrastructure)),
            (Word::Blocked, [Piece::Blocker(Blocker::Design), Piece::Function(function)]) => {
                Some(Ended::Blocked(Cause::Design(Function(function))))
            }
            (Word::Blocked, [Piece::Blocker(Blocker::Question), Piece::Detail(detail)]) => {
                Cited::read(detail).map(|cited| Ended::Blocked(Cause::Question(cited)))
            }
            (Word::Done | Word::Blocked, _) => None,
        }
    }
}

impl<'text> Grammar<'text> for BranchName<'text> {
    fn read(text: &'text str) -> Option<BranchName<'text>> {
        match Whole::exactly(text)? {
            [Piece::Branch(branch)] => Some(BranchName(branch)),
            [
                Piece::Ended(_)
                | Piece::Pull(_)
                | Piece::Head(_)
                | Piece::Blocker(_)
                | Piece::Function(_)
                | Piece::Detail(_),
            ] => None,
        }
    }
}

impl<'text> Grammar<'text> for Function<'text> {
    fn read(text: &'text str) -> Option<Function<'text>> {
        match Whole::exactly(text)? {
            [Piece::Function(function)] => Some(Function(function)),
            [
                Piece::Ended(_)
                | Piece::Pull(_)
                | Piece::Branch(_)
                | Piece::Head(_)
                | Piece::Blocker(_)
                | Piece::Detail(_),
            ] => None,
        }
    }
}

impl fmt::Display for Function<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.0)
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

impl<'text> Grammar<'text> for AgentReport<'text> {
    fn read(text: &'text str) -> Option<AgentReport<'text>> {
        match Whole::tokens(text)?.as_slice() {
            [Piece::Ended(word), aimed, Piece::Head(head), rest @ ..] => {
                let ended = Piece::ended(*word, rest)?;
                aimed.target().map(|target| AgentReport { ended, target, head })
            }
            [..] => None,
        }
    }
}

impl<'text> AgentReport<'text> {
    #[must_use]
    pub fn ended(&self) -> Ended<'text> {
        self.ended
    }

    #[must_use]
    pub fn target(&self) -> Target<'text> {
        self.target
    }

    #[must_use]
    pub fn head(&self) -> &'text str {
        self.head
    }
}

impl Grammar<'_> for JobLink {
    fn read(text: &str) -> Option<JobLink> {
        Linked::lexer(text)
            .filter_map(|linked| linked.ignoring(Unlexed::NotThisGrammar))
            .filter_map(|linked| match linked {
                Linked::Job(job) => Some(JobLink(job)),
                Linked::Text | Linked::Slash => None,
            })
            .last()
    }
}

impl JobLink {
    #[must_use]
    pub fn job(self) -> NonZeroU64 {
        self.0
    }
}

impl Grammar<'_> for MissedMutant {
    fn read(line: &str) -> Option<MissedMutant> {
        Logged::lexer(line).filter_map(|logged| logged.ignoring(Unlexed::NotThisGrammar)).find_map(
            |logged| match logged {
                Logged::Missed => Some(MissedMutant),
                Logged::Word => None,
            },
        )
    }
}
