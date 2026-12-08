use std::collections::{BTreeMap, BTreeSet};
use std::mem::discriminant;
use std::sync::Arc;

use file_ports::Location;
use newtype::{Newtype, Wrapping};

use crate::model::{Attribute, Impl, Name, Type};

#[derive(Newtype, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub(crate) struct Named(String);

#[derive(Newtype, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub(crate) struct Line(usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Kind {
    File,
    Crate,
    Module,
    Type,
    Trait,
    Macro,
    Term,
    Meta,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub(crate) struct Item {
    kind: Kind,
    krate: Named,
    path: Vec<Named>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Grain {
    Whole,
    Rooted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Anchor {
    Rooted,
    Below,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Relation {
    Declares,
    Exports,
    Mentions,
    Calls,
    Implements,
    Fills,
    Builds,
    Returns,
    Holds,
    Situates,
    Names(Anchor),
    Binds(Anchor),
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub(crate) struct Claim {
    pub subject: Item,
    pub relation: Relation,
    pub object: Item,
    pub line: Line,
}

pipeline::measured! {
    #[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
    pub(crate) struct Claims {
        held: BTreeSet<Claim>,
    }
}

impl Item {
    pub(crate) fn of(kind: Kind, krate: &str, path: &[String]) -> Item {
        let within = path.iter().map(|step| Named::new(step.clone())).collect();
        Item { kind, krate: Named::new(krate.to_owned()), path: within }
    }

    pub(crate) fn file(krate: &str, shown: &Arc<Location>) -> Item {
        Item::of(Kind::File, krate, &[shown.display().to_string()])
    }

    pub(crate) fn typed(ty: Type<'_>, krate: &str) -> Item {
        let bare = ty.bare();
        let spelled = bare.path().map(super::model::Path::spelled);
        Item::of(Kind::Type, krate, &spelled.unwrap_or_else(|| vec![bare.tokens().text()]))
    }

    pub(crate) fn named(&self, spelled: &str) -> Option<&Item> {
        Some(self).filter(|item| item.shown() == spelled)
    }

    pub(crate) fn kinded(&self, kind: Kind) -> Option<&Item> {
        Some(self).filter(|item| item.kind == kind)
    }

    pub(crate) fn shown(&self) -> &str {
        self.path.last().map_or_else(|| self.krate.inner().as_str(), |last| last.inner().as_str())
    }

    pub(crate) fn rooted(kind: Kind, krate: &str, root: &Arc<Location>, within: &[String]) -> Item {
        let under = [root.display().to_string()].into_iter().chain(within.iter().cloned());
        Item::of(kind, krate, &under.collect::<Vec<String>>())
    }

    pub(crate) fn crated(&self, grain: Grain) -> Item {
        match grain {
            Grain::Whole => Item::of(Kind::Crate, self.krate.inner(), &[]),
            Grain::Rooted => {
                let root = self.path.first().map_or_default(|first| vec![first.inner().clone()]);
                Item::of(Kind::Module, self.krate.inner(), &root)
            }
        }
    }

    pub(crate) fn sibling<'held>(&self, other: &'held Item) -> Option<&'held Item> {
        Some(other).filter(|item| item.krate == self.krate)
    }

    pub(crate) fn within(&self) -> Vec<String> {
        let steps = self.path.iter().map(|step| step.inner().clone());
        steps.collect::<Vec<String>>().split_first().map_or_default(|(_root, within)| within.to_vec())
    }
}

impl Relation {
    pub(crate) fn anchor(self) -> Option<Anchor> {
        match self {
            Relation::Names(anchor) | Relation::Binds(anchor) => Some(anchor),
            Relation::Declares
            | Relation::Exports
            | Relation::Mentions
            | Relation::Calls
            | Relation::Implements
            | Relation::Fills
            | Relation::Builds
            | Relation::Returns
            | Relation::Holds
            | Relation::Situates => None,
        }
    }
}

impl Claim {
    pub(crate) fn new(subject: Item, relation: Relation, object: Item, line: usize) -> Claim {
        Claim { subject, relation, object, line: Line::new(line) }
    }

    pub(crate) fn implemented(item: Impl<'_>, krate: &str) -> Option<Claim> {
        let implemented = item.implemented().and_then(|path| path.names().next_back()).map(Name::text)?;
        let opening = item.attributes().iter().next().map_or(item.line(), Attribute::line);
        let ty = Item::typed(item.ty(), krate);
        Some(Claim::new(ty, Relation::Implements, Item::of(Kind::Trait, krate, &[implemented]), opening))
    }
}

#[derive(strum::IntoStaticStr, Clone, Copy, Debug, PartialEq, Eq)]
#[strum(serialize_all = "kebab-case")]
pub(crate) enum Read {
    Shipped,
    Tests,
    Elsewhere,
}

impl Read {
    pub(crate) fn of(place: crate::source::Place) -> Read {
        match place {
            crate::source::Place::Shipped => Read::Shipped,
            crate::source::Place::Tests => Read::Tests,
            crate::source::Place::Elsewhere => Read::Elsewhere,
        }
    }

    pub(crate) fn spelled(self) -> &'static str {
        self.into()
    }

    pub(crate) fn situating(item: &Item) -> Option<Read> {
        let every = [Read::Shipped, Read::Tests, Read::Elsewhere];
        every.into_iter().find(|read| item.named(read.spelled()).is_some())
    }
}

impl Claims {
    pub(crate) fn of(held: impl IntoIterator<Item = Claim>) -> Claims {
        Claims { held: held.into_iter().collect() }
    }

    pub(crate) fn stated(&self, relation: Relation) -> impl Iterator<Item = &Claim> {
        let wanted = discriminant(&relation);
        self.held.iter().filter(move |claim| discriminant(&claim.relation) == wanted)
    }
}

pipeline::measured! {
    #[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
    pub(crate) struct Claimed {
        files: BTreeMap<Named, Claims>,
    }
}

impl Claimed {
    pub(crate) fn at(file: &Arc<Location>, krate: &str, read: Read, own: Option<String>, claims: Claims) -> Claimed {
        let shown = Item::file(krate, file);
        let placed = Item::of(Kind::Meta, krate, &[read.spelled().to_owned()]);
        let situated = Claim::new(shown.clone(), Relation::Situates, placed, 0);
        let compiled = own.map(|named| Claim::new(shown, Relation::Situates, Item::of(Kind::Crate, &named, &[]), 0));
        let situation = Claims::of([situated].into_iter().chain(compiled));
        let held = <Claims as pipeline::Measure>::joined(claims, situation);
        Claimed { files: BTreeMap::from([(Named::new(file.display().to_string()), held)]) }
    }

    pub(crate) fn files(&self) -> impl Iterator<Item = Filed<'_>> {
        self.files.iter().map(|(file, claims)| Filed { file, claims })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Filed<'held> {
    pub file: &'held Named,
    pub claims: &'held Claims,
}

impl Filed<'_> {
    pub(crate) fn shown(&self) -> Arc<Location> {
        Arc::new(Location::from(self.file.inner().as_str()))
    }

    pub(crate) fn situation(&self) -> Read {
        let mut stated = self.claims.stated(Relation::Situates);
        stated.find_map(|claim| Read::situating(&claim.object)).unwrap_or(Read::Elsewhere)
    }

    pub(crate) fn compiled(&self) -> Option<&Item> {
        let mut stated = self.claims.stated(Relation::Situates);
        stated.find_map(|claim| claim.object.kinded(Kind::Crate))
    }
}
