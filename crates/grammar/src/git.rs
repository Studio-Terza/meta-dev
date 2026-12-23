use std::convert::Infallible;

use file_ports::{Location, Text};
use invariants::Ignoring;
use json_derive::Foreign;
use logos::{Logos, skip};
use number_ports::Ordinal;
use pipeline::{Stepping, Walk};

use crate::lines::Lines;
use crate::report::BranchName;
use crate::{Grammar, Prefixed, Unlexed, Unread, Whole};

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Key {
    #[token("worktree ")]
    Worktree,
    #[token("HEAD ")]
    Head,
    #[token("branch refs/heads/")]
    Branch,
}

#[derive(Logos, Clone, Debug, PartialEq, Eq)]
enum Commit {
    #[regex("[0-9a-f]{40}", |lexer| Text::from(lexer.slice()))]
    Sha(Text),
}

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Diffed {
    #[token("--- a/")]
    Base,
    #[token("--- /dev/null")]
    Added,
    #[token("@@ -")]
    Hunk,
}

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Ranged {
    #[regex("[0-9]+", |lexer| lexer.slice().parse::<Ordinal>().ignoring(Unlexed::OutOfRange))]
    Count(Ordinal),
    #[token(",")]
    Comma,
    #[token("+")]
    Plus,
    #[regex(" [^\n]*", skip, allow_greedy = true)]
    Rest,
}

#[derive(Logos, Clone, Debug, PartialEq, Eq)]
enum Blamed {
    #[regex("[0-9a-f]{40}", |lexer| Text::from(lexer.slice()))]
    #[regex(r"\^[0-9a-f]{40}", |lexer| lexer.slice().get(1..).map(Text::from))]
    Sha(Text),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Worktree {
    path: Location,
    head: Option<Text>,
    branch: Option<BranchName>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hunk {
    path: Location,
    range: Range,
}

#[derive(Foreign, derive_more::Display, Clone, Copy, Debug, PartialEq, Eq)]
#[display("{from},+{lines}")]
pub struct Range {
    from: Ordinal,
    lines: Ordinal,
}

#[derive(Foreign, Clone, Debug, PartialEq, Eq)]
pub struct Hunks(Vec<Hunk>);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Reading {
    path: Option<Location>,
    hunks: Vec<Hunk>,
}

#[derive(Foreign, Clone, Debug, PartialEq, Eq)]
pub struct Blames(Vec<Text>);

#[derive(Foreign, Clone, Debug, PartialEq, Eq)]
pub struct Worktrees(Vec<Worktree>);

#[derive(Debug, Default)]
struct Listing(Vec<Worktree>);

impl Grammar for Worktrees {
    type Unread = Infallible;

    fn parsed(listed: &Text) -> Result<Worktrees, Infallible> {
        let keyed = Lines::from(listed).into_iter().filter_map(|line| Whole::prefixed::<Key>(&line));
        Ok(Worktrees(Walk::stepped(Listing::default(), keyed).0))
    }
}

impl Stepping for Listing {
    type Item = Prefixed<Key>;

    fn stepped(self, Prefixed { token, rest }: Prefixed<Key>) -> Listing {
        let Listing(mut listed) = self;
        let kept: Vec<Worktree> = match (token, listed.pop()) {
            (Key::Worktree, open) => {
                let begun = Worktree { path: Location::from(&rest), head: None, branch: None };
                open.into_iter().chain([begun]).collect()
            }
            (Key::Head, Some(open)) => {
                let head = Whole::exactly(&rest).map(|[Commit::Sha(sha)]| sha);
                vec![Worktree { head: head.or(open.head), ..open }]
            }
            (Key::Branch, Some(open)) => vec![Worktree { branch: BranchName::read(&rest), ..open }],
            (Key::Head | Key::Branch, None) => Vec::new(),
        };
        Listing(listed.into_iter().chain(kept).collect())
    }
}

impl Worktrees {
    #[must_use]
    pub fn listed(&self) -> &[Worktree] {
        &self.0
    }
}

impl Grammar for Hunks {
    type Unread = Infallible;

    fn parsed(diff: &Text) -> Result<Hunks, Infallible> {
        let keyed = Lines::from(diff).into_iter().filter_map(|line| Whole::prefixed::<Diffed>(&line));
        Ok(Hunks(Walk::stepped(Reading::default(), keyed).hunks))
    }
}

impl Grammar for Blames {
    type Unread = Infallible;

    fn parsed(blamed: &Text) -> Result<Blames, Infallible> {
        let read = Lines::from(blamed).into_iter().filter_map(|line| Whole::prefixed(&line));
        Ok(Blames(read.map(|Prefixed { token: Blamed::Sha(sha), .. }| sha).collect()))
    }
}

impl Stepping for Reading {
    type Item = Prefixed<Diffed>;

    fn stepped(self, Prefixed { token, rest }: Prefixed<Diffed>) -> Reading {
        let Reading { path, hunks } = self;
        match (token, path) {
            (Diffed::Base, _path) => Reading { path: Some(Location::from(&rest)), hunks },
            (Diffed::Added, _path) => Reading { path: None, hunks },
            (Diffed::Hunk, Some(named)) => {
                let hunk = Range::removed(&rest).map(|range| Hunk { path: named.clone(), range });
                Reading { path: Some(named), hunks: hunks.into_iter().chain(hunk).collect() }
            }
            (Diffed::Hunk, None) => Reading { path: None, hunks },
        }
    }
}

impl Range {
    fn removed(range: &Text) -> Option<Range> {
        match Whole::tokens::<Ranged>(range)?.as_slice() {
            [Ranged::Count(from), Ranged::Comma, Ranged::Count(lines)] => Some(Range { from: *from, lines: *lines }),
            [Ranged::Count(from)] => Some(Range { from: *from, lines: Ordinal::default() }),
            _unranged => None,
        }
    }
}

impl Hunks {
    #[must_use]
    pub fn listed(&self) -> &[Hunk] {
        &self.0
    }
}

impl Blames {
    #[must_use]
    pub fn listed(&self) -> &[Text] {
        &self.0
    }
}

impl Hunk {
    pub fn made<Held>(&self, built: impl FnOnce(&Location, Range) -> Held) -> Held {
        built(&self.path, self.range)
    }
}

impl Grammar for Range {
    type Unread = Unread;

    fn parsed(text: &Text) -> Result<Range, Unread> {
        match Whole::tokens::<Ranged>(text).ok_or(Unread)?.as_slice() {
            [Ranged::Count(from), Ranged::Comma, Ranged::Plus, Ranged::Count(lines)] => {
                Ok(Range { from: *from, lines: *lines })
            }
            _unranged => Err(Unread),
        }
    }
}

impl Worktree {
    pub fn made<Held>(&self, built: impl FnOnce(&Location, Option<&Text>, Option<&BranchName>) -> Held) -> Held {
        built(&self.path, self.head.as_ref(), self.branch.as_ref())
    }
}
