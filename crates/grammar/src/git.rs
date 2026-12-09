use logos::Logos;
use pipeline::{Stepping, Walk};

use crate::report::BranchName;
use crate::{Grammar, Whole};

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Worktree<'text> {
    path: &'text str,
    head: Option<&'text str>,
    branch: Option<BranchName<'text>>,
}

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
