use std::convert::Infallible;
use std::vec::IntoIter;

use file_ports::Location;
use grammar::{Grammar, Whole};
use json_derive::Foreign;
use logos::Logos;

use crate::{Branch, CommitSha};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Checkout {
    pub path: Location,
    pub branch: Branch,
    pub head: CommitSha,
}

#[derive(Foreign, Clone, Debug, PartialEq, Eq)]
pub struct Checkouts(Vec<Checkout>);

#[derive(Logos, Clone, Debug, PartialEq, Eq)]
#[logos(skip "\n")]
enum Listed {
    #[regex("worktree [^\n]+\nHEAD [0-9a-f]{40}\nbranch [^\n]+", |entry| Checkout::listed(entry.slice()), allow_greedy = true)]
    Checkout(Checkout),
    #[regex("[^\n]+", allow_greedy = true)]
    Other,
}

#[derive(Logos, Clone, Debug, PartialEq, Eq)]
#[logos(skip "\n")]
enum Line {
    #[regex("worktree [^\n]+", |line| line.slice().get(9..).map(Location::from), allow_greedy = true)]
    Path(Location),
    #[regex("HEAD [^\n]+", |line| line.slice().get(5..).and_then(Whole::spelled), allow_greedy = true)]
    Head(CommitSha),
    #[regex("branch refs/heads/[^\n]+", |line| line.slice().get(18..).and_then(Whole::spelled), allow_greedy = true)]
    Branch(Branch),
}

impl Checkout {
    fn listed(entry: &str) -> Option<Checkout> {
        match Whole::exactly(entry)? {
            [Line::Path(path), Line::Head(head), Line::Branch(branch)] => Some(Checkout { path, branch, head }),
            [Line::Path(_) | Line::Head(_) | Line::Branch(_), _, _] => None,
        }
    }
}

impl Grammar for Checkouts {
    type Unread = Infallible;

    fn parsed(printed: &str) -> Result<Checkouts, Infallible> {
        let checkouts = Whole::known(printed).filter_map(|listed| match listed {
            Listed::Checkout(checkout) => Some(checkout),
            Listed::Other => None,
        });
        Ok(Checkouts(checkouts.collect()))
    }
}

impl IntoIterator for Checkouts {
    type Item = Checkout;
    type IntoIter = IntoIter<Checkout>;

    fn into_iter(self) -> IntoIter<Checkout> {
        self.0.into_iter()
    }
}
