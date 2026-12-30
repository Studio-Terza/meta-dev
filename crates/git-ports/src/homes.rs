use std::collections::BTreeSet;
use std::convert::Infallible;

use dispatch_ports::{Call, DispatchFailure, Ran};
use file_ports::{Location, Text};
use grammar::{Listing, Spelt};
use newtype::Newtype;
use timer_ports::Timeout;

use crate::Git;

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, thiserror::Error)]
pub enum Homed {
    #[error("{0} is under a home directory; what git tracks is published, so name another root")]
    Named(Text),
    #[error("cannot search what git tracks for home directories: {0}")]
    Unsearched(Text),
}

impl Listing for Homed {
    type Item = Text;
    type Unread = Infallible;

    fn listed(printed: &str) -> Result<Vec<Text>, Infallible> {
        Text::lined(printed)
    }
}

impl Homed {
    const WORDS: [&'static str; 8] =
        ["grep", "--line-number", "--text", "--only-matching", "--extended-regexp", "/(Users|home)/", "--", ":/"];
    const OVERDUE: &'static str = "git did not finish";

    #[must_use]
    pub fn search(directory: Location) -> Call {
        Call::new(Git::PROGRAM, Homed::WORDS.map(str::to_owned).to_vec(), directory, Timeout::new(Git::QUICK))
    }

    #[must_use]
    pub fn found(searched: Result<Ran, DispatchFailure>) -> BTreeSet<Homed> {
        match searched {
            Ok(Ran::Succeeded(printed)) => {
                let Ok(named) = printed.listed::<Homed>();
                named.into_iter().map(Homed::Named).collect()
            }
            Ok(Ran::Failed(_printed, complained)) => {
                let Ok(said) = complained.listed::<Homed>();
                said.into_iter().map(Homed::Unsearched).collect()
            }
            Ok(Ran::Overdue) => BTreeSet::from([Homed::Unsearched(Text::new(Homed::OVERDUE.to_owned()))]),
            Err(failure) => BTreeSet::from([Homed::Unsearched(Text::new(failure.to_string()))]),
        }
    }
}
