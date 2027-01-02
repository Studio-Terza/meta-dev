use std::collections::BTreeSet;
use std::convert::Infallible;
use std::fmt;

use dispatch_ports::{Call, Complained, Ran, Unanswered};
use file_ports::{Location, Text};
use grammar::{Listing, Spelt};
use newtype::Newtype;
use timer_ports::Timeout;

use crate::Git;

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Homed(Text);

impl Listing for Homed {
    type Item = Text;
    type Unread = Infallible;

    fn listed(printed: &str) -> Result<Vec<Text>, Infallible> {
        Text::lined(printed)
    }
}

impl fmt::Display for Homed {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Homed(named) = self;
        write!(formatter, "{named} is under a home directory; what git tracks is published, so name another root")
    }
}

impl Homed {
    const WORDS: [&'static str; 8] =
        ["grep", "--line-number", "--text", "--only-matching", "--extended-regexp", "/(Users|home)/", "--", ":/"];

    #[must_use]
    pub fn search(directory: Location) -> Call {
        Call::new(Git::PROGRAM, Homed::WORDS.map(str::to_owned).to_vec(), directory, Timeout::new(Git::QUICK))
    }

    pub fn found(searched: Ran) -> Result<BTreeSet<Homed>, Unanswered> {
        if let Ran::Failed(_, complained) = &searched
            && *complained == Complained::default()
        {
            Ok(BTreeSet::new())
        } else {
            let Ok(named) = searched.succeeded()?.listed::<Homed>();
            Ok(named.into_iter().map(Homed).collect())
        }
    }
}
