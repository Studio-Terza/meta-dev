use std::fmt;
use std::num::ParseIntError;
use std::str::FromStr;

use json_ports::{Ours, Provenance};
use serde::{Deserialize, Serialize};

use crate::Measure;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
#[serde(transparent)]
pub struct Count(usize);

impl Count {
    pub const ONE: Count = Count(1);

    #[must_use]
    pub fn of(things: impl IntoIterator) -> Count {
        Count(things.into_iter().count())
    }

    #[must_use]
    pub fn less(self, other: Count) -> Count {
        Count(self.0.saturating_sub(other.0))
    }

    #[must_use]
    pub fn over(self, shares: Count) -> Count {
        Count(self.0.div_ceil(shares.0.max(1)))
    }

    pub fn below(self) -> impl Iterator<Item = Count> {
        (0..self.0).map(Count)
    }
}

impl Provenance for Count {
    type Origin = Ours;
}

impl Measure for Count {
    fn joined(self, other: Count) -> Count {
        Count(self.0.saturating_add(other.0))
    }
}

impl fmt::Display for Count {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

impl FromStr for Count {
    type Err = ParseIntError;

    fn from_str(text: &str) -> Result<Count, ParseIntError> {
        text.parse().map(Count)
    }
}
