use std::fmt;
use std::num::NonZeroU32;

use invariants::Ignoring;
use json_derive::Foreign;
use logos::Logos;
use pipeline::{Stepping, Walk};

use crate::report::BranchName;
use crate::{Grammar, Unlexed, Unread, Whole};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Porcelain<'text> {
    Path(&'text str),
    Head(&'text str),
    Branch(&'text str),
    Other,
}

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Lined<'text> {
    #[regex("[^\n]+", |lexer| lexer.slice(), allow_greedy = true)]
    Line(&'text str),
    #[token("\n")]
    Break,
}

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Key {
    #[token("worktree ")]
    Worktree,
    #[token("HEAD ")]
    Head,
    #[token("branch refs/heads/")]
    Branch,
}

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Commit<'text> {
    #[regex("[0-9a-f]{40}", |lexer| lexer.slice())]
    Sha(&'text str),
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
    #[regex("[0-9]+", |lexer| Reading::counted(lexer.slice()))]
    Count(NonZeroU32),
    #[token(",")]
    Comma,
    #[token("+")]
    Plus,
    #[regex(" [^\n]*", logos::skip, allow_greedy = true)]
    Rest,
}

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Blamed<'text> {
    #[token("^")]
    Boundary,
    #[regex("[0-9a-f]{40}", |lexer| lexer.slice())]
    Sha(&'text str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Worktree<'text> {
    path: &'text str,
    head: Option<&'text str>,
    branch: Option<BranchName<'text>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hunk<'text> {
    path: &'text str,
    range: Range,
}

#[derive(Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Range {
    from: NonZeroU32,
    lines: NonZeroU32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hunks<'text>(Vec<Hunk<'text>>);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Reading<'text> {
    path: Option<&'text str>,
    hunks: Vec<Hunk<'text>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Blames<'text>(Vec<&'text str>);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Worktrees<'text>(Vec<Worktree<'text>>);

#[derive(Debug)]
struct Listing<'text>(Worktrees<'text>);

impl<'text> From<&'text str> for Worktrees<'text> {
    fn from(listed: &'text str) -> Worktrees<'text> {
        let lines: Vec<Lined<'text>> = Whole::tokens(listed).unwrap_or_default();
        let read = lines.into_iter().filter_map(|lined| match lined {
            Lined::Line(line) => Some(Porcelain::of(line)),
            Lined::Break => None,
        });
        Walk::stepped(Listing(Worktrees::default()), read).0
    }
}

impl<'text> Porcelain<'text> {
    fn of(line: &'text str) -> Porcelain<'text> {
        let keyed = Whole::prefixed::<Key>(line).filter(|prefixed| !prefixed.rest.is_empty());
        match keyed.map(|prefixed| (prefixed.token, prefixed.rest)) {
            Some((Key::Worktree, path)) => Porcelain::Path(path),
            Some((Key::Head, sha)) => Whole::exactly(sha)
                .map_or(Porcelain::Other, |[Commit::Sha(head)]: [Commit<'text>; 1]| Porcelain::Head(head)),
            Some((Key::Branch, branch)) => Porcelain::Branch(branch),
            None => Porcelain::Other,
        }
    }
}

impl<'text> Stepping for Listing<'text> {
    type Item = Porcelain<'text>;

    fn stepped(self, line: Porcelain<'text>) -> Listing<'text> {
        Listing(self.0.heard(line))
    }
}

impl<'text> Worktrees<'text> {
    fn heard(self, line: Porcelain<'text>) -> Worktrees<'text> {
        let Worktrees(mut listed) = self;
        let kept: Vec<Worktree<'text>> = match (line, listed.pop()) {
            (Porcelain::Path(path), open) => {
                open.into_iter().chain([Worktree { path, head: None, branch: None }]).collect()
            }
            (Porcelain::Head(head), Some(open)) => vec![Worktree { head: Some(head), ..open }],
            (Porcelain::Branch(branch), Some(open)) => vec![Worktree { branch: BranchName::read(branch), ..open }],
            (Porcelain::Head(_) | Porcelain::Branch(_) | Porcelain::Other, open) => open.into_iter().collect(),
        };
        Worktrees(listed.into_iter().chain(kept).collect())
    }
}

impl<'text> Worktrees<'text> {
    #[must_use]
    pub fn listed(&self) -> &[Worktree<'text>] {
        &self.0
    }
}

impl<'text> From<&'text str> for Hunks<'text> {
    fn from(diff: &'text str) -> Hunks<'text> {
        let lines: Vec<Lined<'text>> = Whole::tokens(diff).unwrap_or_default();
        let read = lines.into_iter().filter_map(|lined| match lined {
            Lined::Line(line) => Some(line),
            Lined::Break => None,
        });
        Hunks(Walk::stepped(Reading::default(), read).hunks)
    }
}

impl<'text> From<&'text str> for Blames<'text> {
    fn from(blamed: &'text str) -> Blames<'text> {
        let lines: Vec<Lined<'text>> = Whole::tokens(blamed).unwrap_or_default();
        let read = lines.into_iter().filter_map(|lined| match lined {
            Lined::Line(line) => Blames::sha(line),
            Lined::Break => None,
        });
        Blames(read.collect())
    }
}

impl<'text> Stepping for Reading<'text> {
    type Item = &'text str;

    fn stepped(self, line: &'text str) -> Reading<'text> {
        let Reading { path, hunks } = self;
        let keyed = Whole::prefixed::<Diffed>(line).map(|prefixed| (prefixed.token, prefixed.rest));
        match (keyed, path) {
            (Some((Diffed::Base, named)), _path) => Reading { path: Some(named), hunks },
            (Some((Diffed::Added, _dev)), _path) => Reading { path: None, hunks },
            (Some((Diffed::Hunk, range)), Some(named)) => {
                let hunk = Reading::ranged(range).map(|read| Hunk { path: named, range: read });
                Reading { path: Some(named), hunks: hunks.into_iter().chain(hunk).collect() }
            }
            (Some((Diffed::Hunk, _)), None) | (None, _) => Reading { path, hunks },
        }
    }
}

impl Reading<'_> {
    fn counted(digits: &str) -> Option<NonZeroU32> {
        digits.parse::<NonZeroU32>().ignoring(Unlexed::OutOfRange)
    }

    fn ranged(range: &str) -> Option<Range> {
        match Whole::tokens::<Ranged>(range)?.as_slice() {
            [Ranged::Count(from), Ranged::Comma, Ranged::Count(lines)] => Some(Range { from: *from, lines: *lines }),
            [Ranged::Count(from)] => Some(Range { from: *from, lines: NonZeroU32::MIN }),
            _unranged => None,
        }
    }
}

impl<'text> Hunks<'text> {
    #[must_use]
    pub fn read(&self) -> &[Hunk<'text>] {
        &self.0
    }
}

impl<'text> Blames<'text> {
    fn sha(line: &'text str) -> Option<&'text str> {
        let read = Whole::prefixed::<Blamed<'text>>(line)?;
        match read.token {
            Blamed::Sha(sha) => Some(sha),
            Blamed::Boundary => match Whole::prefixed::<Blamed<'text>>(read.rest)?.token {
                Blamed::Sha(sha) => Some(sha),
                Blamed::Boundary => None,
            },
        }
    }

    #[must_use]
    pub fn read(&self) -> &[&'text str] {
        &self.0
    }
}

impl<'text> Hunk<'text> {
    #[must_use]
    pub fn path(&self) -> &'text str {
        self.path
    }

    #[must_use]
    pub fn range(&self) -> Range {
        self.range
    }
}

impl Grammar<'_> for Range {
    type Unread = Unread;

    fn parsed(text: &str) -> Result<Range, Unread> {
        match Whole::tokens::<Ranged>(text).ok_or(Unread)?.as_slice() {
            [Ranged::Count(from), Ranged::Comma, Ranged::Plus, Ranged::Count(lines)] => {
                Ok(Range { from: *from, lines: *lines })
            }
            _unranged => Err(Unread),
        }
    }
}

impl fmt::Display for Range {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{},+{}", self.from, self.lines)
    }
}

impl<'text> Worktree<'text> {
    #[must_use]
    pub fn path(&self) -> &'text str {
        self.path
    }

    #[must_use]
    pub fn head(&self) -> Option<&'text str> {
        self.head
    }

    #[must_use]
    pub fn branch(&self) -> Option<BranchName<'text>> {
        self.branch
    }
}
