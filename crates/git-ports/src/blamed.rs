use std::collections::BTreeSet;
use std::convert::Infallible;

use grammar::{Listing, Whole};
use json_derive::Foreign;
use logos::Logos;

use crate::CommitSha;

#[derive(Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Blamed;

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
#[logos(skip "\n")]
enum Line {
    #[regex("[0-9a-f]{40}[^\n]*", |line| line.slice().get(..40).and_then(Whole::spelled), priority = 100, allow_greedy = true)]
    #[regex("\\^[0-9a-f]{40}[^\n]*", |line| line.slice().get(1..41).and_then(Whole::spelled), priority = 100, allow_greedy = true)]
    Last(CommitSha),
    #[regex("[^\n]+", allow_greedy = true)]
    Other,
}

impl Listing for Blamed {
    type Item = CommitSha;

    type Unread = Infallible;

    fn listed(printed: &str) -> Result<Vec<CommitSha>, Infallible> {
        let last = Whole::known(printed).filter_map(|line| match line {
            Line::Last(sha) => Some(sha),
            Line::Other => None,
        });
        Ok(last.collect::<BTreeSet<CommitSha>>().into_iter().collect())
    }
}
