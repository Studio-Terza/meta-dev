use std::ops::RangeInclusive;
use std::sync::Arc;

use file_ports::Location;
use number_ports::Count;
use pipeline::Gathered;

use crate::item::{Claim, Item, Kind, Relation, Step};
use crate::known::Known;
use crate::line::Line;
use crate::named::Named;

#[derive(serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Reach {
    Exported,
    Internal,
}

#[derive(serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Place {
    Shipped,
    Tests,
}

#[derive(serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Start {
    Program,
    Beside,
}

#[derive(Clone, Debug)]
pub struct ModulePath {
    pub root: Item,
    pub own: Item,
    pub reach: Reach,
}

#[derive(Debug)]
pub struct Filing {
    pub path: Arc<Location>,
    pub module: ModulePath,
    pub krate: Item,
    pub compiled: Option<Item>,
    pub place: Place,
    pub start: Start,
    pub lines: Count,
}

#[derive(serde::Deserialize, strum::Display, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
#[strum(serialize_all = "lowercase")]
pub enum Looping {
    Loop,
    #[strum(serialize = "for loop")]
    For,
    #[strum(serialize = "while loop")]
    While,
}

#[derive(serde::Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Said {
    Assigned,
    Attributed(Known),
    Commented,
    Compounded,
    Constant,
    Dropped,
    Erased,
    Lettered(Named),
    Looped(Looping),
    Nested,
    Unanswered,
}

#[derive(serde::Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Utterance {
    pub said: Said,
    pub line: Line,
}

#[derive(Clone, Debug)]
pub struct Declared {
    pub path: ModulePath,
    pub inline: Vec<Named>,
    pub name: Named,
}

#[derive(serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Extent {
    pub named: Named,
    pub lines: RangeInclusive<Line>,
}

#[derive(Debug)]
pub struct Heard {
    pub filing: Arc<Filing>,
    pub declared: Vec<Declared>,
    pub opened: Vec<Item>,
    pub claims: Gathered<Claim>,
    pub spoken: Gathered<Claim>,
    pub said: Gathered<Utterance>,
    pub extents: Gathered<Extent>,
}

impl Reach {
    #[must_use]
    pub fn and(self, inner: Reach) -> Reach {
        match self {
            Reach::Exported => inner,
            Reach::Internal => Reach::Internal,
        }
    }

    #[must_use]
    pub fn exporting(self, above: &Item, held: &Item, line: Line) -> Option<Claim> {
        match self {
            Reach::Exported => Some(Claim::new(above.clone(), Relation::Exports, held.clone(), line)),
            Reach::Internal => None,
        }
    }
}

impl ModulePath {
    #[must_use]
    pub fn child(&self, below: &Named, reach: Reach) -> ModulePath {
        ModulePath {
            root: self.root.clone(),
            own: self.own.stepping([Step::of(Kind::Module, below)]),
            reach: self.reach.and(reach),
        }
    }

    #[must_use]
    pub fn rooted(krate: &Item, shown: &Location) -> ModulePath {
        let root = krate.below(Kind::Module, &[Named::told(shown)]);
        ModulePath { own: root.clone(), root, reach: Reach::Exported }
    }
}
