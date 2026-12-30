use std::collections::BTreeSet;
use std::convert::Infallible;

use std::collections::btree_set;
use std::str::FromStr;

use grammar::{Spelt, Whole};
use json_derive::Foreign;
use logos::Logos;

use crate::CommitSha;

#[derive(Foreign, Clone, Debug, PartialEq, Eq)]
pub struct Blamed(BTreeSet<CommitSha>);

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
#[logos(skip "\n")]
enum Line {
    #[regex("[0-9a-f]{40}[^\n]*", |line| line.slice().get(..40).and_then(CommitSha::spelled), priority = 100, allow_greedy = true)]
    #[regex("\\^[0-9a-f]{40}[^\n]*", |line| line.slice().get(1..41).and_then(CommitSha::spelled), priority = 100, allow_greedy = true)]
    Last(CommitSha),
    #[regex("[^\n]+", allow_greedy = true)]
    Other,
}

impl FromStr for Blamed {
    type Err = Infallible;

    fn from_str(printed: &str) -> Result<Blamed, Infallible> {
        let last = Whole::known(printed).into_iter().filter_map(|line| match line {
            Line::Last(sha) => Some(sha),
            Line::Other => None,
        });
        Ok(Blamed(last.collect()))
    }
}

impl IntoIterator for Blamed {
    type Item = CommitSha;
    type IntoIter = btree_set::IntoIter<CommitSha>;

    fn into_iter(self) -> btree_set::IntoIter<CommitSha> {
        self.0.into_iter()
    }
}
