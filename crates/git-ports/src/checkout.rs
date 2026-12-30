use std::convert::Infallible;
use std::fmt;
use std::str::FromStr;
use std::vec;

use file_ports::Location;
use grammar::{Spelt, Whole};
use json_derive::Foreign;
use logos::Logos;

use crate::{Branch, BranchDelete, CommitSha, Standing, Tip, WorktreeRemove};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Checkout {
    path: Location,
    tip: Tip,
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
    #[regex("HEAD [^\n]+", |line| line.slice().get(5..).and_then(CommitSha::spelled), allow_greedy = true)]
    Head(CommitSha),
    #[regex("branch refs/heads/[^\n]+", |line| line.slice().get(18..).and_then(Branch::spelled), allow_greedy = true)]
    Branch(Branch),
}

impl Checkout {
    #[must_use]
    pub fn new(path: Location, tip: Tip) -> Checkout {
        Checkout { path, tip }
    }

    #[must_use]
    pub fn against(&self, tip: &Tip) -> Standing {
        self.tip.against(tip)
    }

    #[must_use]
    pub fn removal(&self) -> WorktreeRemove {
        WorktreeRemove::Here { directory: self.path.clone() }
    }

    #[must_use]
    pub fn deletion(&self, directory: Location) -> BranchDelete {
        self.tip.deletion(directory)
    }

    fn listed(entry: &str) -> Option<Checkout> {
        match Whole::lexed(entry)?.exactly()? {
            [Line::Path(path), Line::Head(head), Line::Branch(branch)] => {
                Some(Checkout::new(path, Tip::new(branch, head)))
            }
            [Line::Path(_) | Line::Head(_) | Line::Branch(_), _, _] => None,
        }
    }
}

impl fmt::Display for Checkout {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.path.display())
    }
}

impl FromStr for Checkouts {
    type Err = Infallible;

    fn from_str(printed: &str) -> Result<Checkouts, Infallible> {
        let checkouts = Whole::known(printed).into_iter().filter_map(|listed| match listed {
            Listed::Checkout(checkout) => Some(checkout),
            Listed::Other => None,
        });
        Ok(Checkouts(checkouts.collect()))
    }
}

impl IntoIterator for Checkouts {
    type Item = Checkout;
    type IntoIter = vec::IntoIter<Checkout>;

    fn into_iter(self) -> vec::IntoIter<Checkout> {
        self.0.into_iter()
    }
}
