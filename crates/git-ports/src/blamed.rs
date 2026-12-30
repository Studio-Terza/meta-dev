use std::collections::BTreeSet;
use std::convert::Infallible;

use grammar::{Listing, Spelt, Whole};
use logos::Logos;

use crate::CommitSha;

#[derive(Logos, json_derive::Foreign, Clone, Copy, Debug, PartialEq, Eq)]
#[logos(skip "\n")]
enum Line {
    #[regex("[0-9a-f]{40}[^\n]*", |line| line.slice().get(..40).and_then(CommitSha::spelled), priority = 100, allow_greedy = true)]
    #[regex("\\^[0-9a-f]{40}[^\n]*", |line| line.slice().get(1..41).and_then(CommitSha::spelled), priority = 100, allow_greedy = true)]
    Last(CommitSha),
    #[regex("[^\n]+", allow_greedy = true)]
    Other,
}

impl Listing for CommitSha {
    type Item = CommitSha;
    type Unread = Infallible;

    fn listed(printed: &str) -> Result<Vec<CommitSha>, Infallible> {
        let last = Whole::known(printed).into_iter().filter_map(|line| match line {
            Line::Last(sha) => Some(sha),
            Line::Other => None,
        });
        Ok(last.collect::<BTreeSet<CommitSha>>().into_iter().collect())
    }
}
