use std::sync::Arc;

use file_ports::{Location, Naming, Text};
use invariants::Ignoring;
use json_ports::Switch;
use number_ports::Count;
use pipeline::Gathered;

use crate::claims::{Claim, Item, Kind, Step};
use crate::finding::Line;
use crate::ignored::Ignored;
use crate::known::Known;
use crate::model::Reach;
use crate::named::Named;
use crate::tree::Filed;
use crate::workspace::{CrateKind, Folder, Package};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Place {
    Shipped,
    Tests,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Start {
    Program,
    Beside,
}

#[derive(Clone, Debug)]
pub(crate) struct ModulePath {
    pub root: Item,
    pub own: Item,
    pub reach: Reach,
}

#[derive(Debug)]
pub(crate) struct Filing {
    pub file: Named,
    pub path: Arc<Location>,
    pub module: ModulePath,
    pub krate: Item,
    pub compiled: Option<Item>,
    pub place: Place,
    pub start: Start,
    pub lines: Count,
}

#[derive(strum::Display, Clone, Copy, Debug, PartialEq, Eq)]
#[strum(serialize_all = "lowercase")]
pub(crate) enum Looping {
    Loop,
    #[strum(serialize = "for loop")]
    For,
    #[strum(serialize = "while loop")]
    While,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Said {
    Assigned,
    Attributed(Known),
    Commented,
    Compounded,
    Dropped,
    Erased,
    Lifetime(Named),
    Looped(Looping),
    Nested,
    Unanswered,
}

#[derive(Clone, Debug)]
pub(crate) struct Utterance {
    pub said: Said,
    pub line: Line,
}

#[derive(Clone, Debug)]
pub(crate) struct Declared {
    pub path: ModulePath,
    pub inline: Vec<Named>,
    pub name: Named,
}

#[derive(Debug)]
pub(crate) struct Heard {
    pub filing: Arc<Filing>,
    pub declared: Vec<Declared>,
    pub claims: Gathered<Claim>,
    pub spoken: Gathered<Claim>,
    pub said: Gathered<Utterance>,
}

impl ModulePath {
    pub(crate) fn child(&self, below: &Named, reach: Reach) -> ModulePath {
        ModulePath {
            root: self.root.clone(),
            own: self.own.stepping([Step::of(Kind::Module, below)]),
            reach: self.reach.and(reach),
        }
    }

    pub(crate) fn rooted(package: &Package, shown: &Location) -> ModulePath {
        let root = package.krate.below(Kind::Module, &[Named::from(shown)]);
        ModulePath { own: root.clone(), root, reach: Reach::Exported }
    }
}

impl Filing {
    pub(crate) fn new(
        package: &Package,
        real: &Location,
        path: Arc<Location>,
        module: ModulePath,
        reached: CrateKind,
        text: &Text,
    ) -> Filing {
        let place = match Filing::situated(package, real).unwrap_or(reached) {
            CrateKind::Library | CrateKind::Binary | CrateKind::Build => Place::Shipped,
            CrateKind::Tests | CrateKind::Examples | CrateKind::Benches => Place::Tests,
        };
        let started = match reached {
            CrateKind::Binary => real.name(Naming::Whole) == Some(Location::from(Filed::Main)),
            CrateKind::Library => module.own == module.root && package.proc_macro == Switch::On,
            CrateKind::Build | CrateKind::Tests | CrateKind::Examples | CrateKind::Benches => false,
        };
        Filing {
            file: Named::from(&*path),
            path,
            module,
            krate: package.krate.clone(),
            compiled: (place == Place::Shipped && reached != CrateKind::Binary).then(|| package.krate.clone()),
            place,
            start: if started { Start::Program } else { Start::Beside },
            lines: Count::of(text.as_ref().bytes().filter(|byte| *byte == b'\n')),
        }
    }

    fn situated(package: &Package, real: &Location) -> Option<CrateKind> {
        let first = Location::from(package.inside(real)?.components().next()?);
        let folder = || first.to_string().parse::<Folder>().ignoring(Ignored::Unfiled).map(CrateKind::from);
        (first == Location::from(Filed::Sources)).then_some(CrateKind::Library).or_else(folder)
    }
}
