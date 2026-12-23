use std::ops::RangeInclusive;

use file_ports::{Location, Text};
use graph::{Line, Named as Spoken, Program};
use newtype_derive::{Deserialize, Display, Newtype, Serialize};
use workspace::{Spotted, Tree};

#[derive(Newtype, Deserialize, Serialize, Display, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Named(Text);

#[derive(Newtype, Deserialize, Serialize, Display, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Behaviour(Text);

#[derive(Newtype, Deserialize, Serialize, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Placed(Location);

impl Placed {
    pub(crate) fn spotted(&self, tree: &Tree) -> Spotted {
        tree.spotted(&self.0)
    }
}

impl Named {
    pub(crate) fn placed(&self, program: &Program, shown: &Location) -> Vec<RangeInclusive<Line>> {
        program.placed(shown, &Spoken::told(self))
    }
}
