use std::collections::BTreeMap;
use std::fmt;
use std::mem::discriminant;
use std::sync::Arc;

use file_ports::Location;
use newtype::{Newtype, Ours};

use crate::finding::Found;
use crate::model::{Attribute, Impl, Mutability, Name, Receiver, Rooting, Type};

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
    Local,
    Program,
    Protocol,
    Shape,
    Meta,
}

#[derive(
    strum::IntoStaticStr, Ours, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
#[strum(serialize_all = "kebab-case")]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Mark {
    Shipped,
    Tests,
    Elsewhere,
    Tested,
    RealAdapter,
    Port,
    AdmitsEverything,
    AdmitsOwn,
    AdmitsNothing,
    Failure,
    UsedWhole,
    Exported,
    Consumed,
    Observed,
    Transitioned,
    Detached,
    Borrowed,
    Mutated,
    Returned,
    Coloured,
    Held,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub(crate) enum Step {
    Named { kind: Kind, name: Named },
    Marked(Mark),
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub(crate) struct Item {
    krate: Named,
    path: Vec<Step>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Grain {
    Whole,
    Rooted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Writing {
    Rooted,
    Below,
    Global,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Anchor {
    Written(Writing),
    Known,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Relation {
    Declares,
    Exports,
    Mentions,
    Calls,
    Implements,
    Fills(Anchor),
    Builds,
    Returns,
    Holds,
    Situates,
    Names(Anchor),
    Binds(Anchor),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Written {
    pub names: Vec<String>,
    pub writing: Writing,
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
        held: Vec<Claim>,
    }
}

impl Named {
    pub(crate) fn read(&self) -> &str {
        &self.0
    }
}

impl Line {
    pub(crate) fn found(self, problem: impl fmt::Display, fix: &'static str) -> Found {
        Found::at(self.0, problem, fix)
    }

    pub(crate) fn number(self) -> usize {
        self.0
    }
}

impl Step {
    pub(crate) fn of(kind: Kind, name: &str) -> Step {
        Step::Named { kind, name: Named::new(name.to_owned()) }
    }

    pub(crate) fn spot(at: usize) -> Step {
        Step::of(Kind::Shape, &at.to_string())
    }

    pub(crate) fn kind(&self) -> Kind {
        match self {
            Step::Named { kind, .. } => *kind,
            Step::Marked(_) => Kind::Meta,
        }
    }

    pub(crate) fn mark(&self) -> Option<Mark> {
        match self {
            Step::Marked(held) => Some(*held),
            Step::Named { .. } => None,
        }
    }

    pub(crate) fn kinded(&self, kind: Kind) -> Option<&Step> {
        Some(self).filter(|step| step.kind() == kind)
    }

    pub(crate) fn marked(&self, mark: Mark) -> Option<Mark> {
        match self {
            Step::Marked(held) => Some(*held).filter(|found| *found == mark),
            Step::Named { .. } => None,
        }
    }

    pub(crate) fn shown(&self) -> &str {
        match self {
            Step::Named { name, .. } => name.read(),
            Step::Marked(mark) => (*mark).into(),
        }
    }
}

impl Item {
    pub(crate) fn of(kind: Kind, krate: &str, path: &[String]) -> Item {
        let within = path.split_last().map(|(last, under)| {
            let steps = under.iter().map(|step| Step::of(Kind::Module, step));
            steps.chain([Step::of(kind, last)]).collect()
        });
        Item { krate: Named::new(krate.to_owned()), path: within.unwrap_or_default() }
    }

    pub(crate) fn stepped(krate: &str, path: Vec<Step>) -> Item {
        Item { krate: Named::new(krate.to_owned()), path }
    }

    pub(crate) fn file(krate: &str, shown: &Arc<Location>) -> Item {
        Item::of(Kind::File, krate, &[shown.display().to_string()])
    }

    pub(crate) fn marked(krate: &str, mark: Mark) -> Item {
        Item::stepped(krate, vec![Step::Marked(mark)])
    }

    pub(crate) fn holds(&self, mark: Mark) -> Option<Mark> {
        self.path.last().and_then(|last| last.marked(mark))
    }

    pub(crate) fn sole(&self) -> Option<Mark> {
        let lone = self.path.first().filter(|_step| self.path.len() == 1)?;
        lone.mark()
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
        Some(self).filter(|item| item.kind() == kind)
    }

    pub(crate) fn kind(&self) -> Kind {
        self.path.last().map_or(Kind::Crate, Step::kind)
    }

    pub(crate) fn shown(&self) -> &str {
        self.path.last().map_or_else(|| self.krate.read(), Step::shown)
    }

    pub(crate) fn steps(&self) -> &[Step] {
        &self.path
    }

    pub(crate) fn rooted(kind: Kind, krate: &str, root: &Arc<Location>, within: &[String]) -> Item {
        let under = [root.display().to_string()].into_iter().chain(within.iter().cloned());
        Item::of(kind, krate, &under.collect::<Vec<String>>())
    }

    pub(crate) fn crated(&self, grain: Grain) -> Item {
        match grain {
            Grain::Whole => Item::stepped(self.krate.read(), Vec::new()),
            Grain::Rooted => {
                let root = self.path.first().map_or_default(|first| vec![first.clone()]);
                Item::stepped(self.krate.read(), root)
            }
        }
    }

    pub(crate) fn sibling<'held>(&self, other: &'held Item) -> Option<&'held Item> {
        Some(other).filter(|item| item.krate == self.krate)
    }

    pub(crate) fn marking(&self, mark: Mark) -> Item {
        self.stepping([Step::Marked(mark)])
    }

    pub(crate) fn stepping(&self, deeper: impl IntoIterator<Item = Step>) -> Item {
        let steps = self.path.iter().cloned().chain(deeper);
        Item { krate: self.krate.clone(), path: steps.collect() }
    }

    pub(crate) fn exported(&self) -> Item {
        let named: Vec<String> = self.path.last().map(|last| last.shown().to_owned()).into_iter().collect();
        Item::of(self.kind(), self.krate.read(), &named)
    }

    pub(crate) fn placed(&self) -> Option<&Item> {
        self.kinded(Kind::File).or_else(|| self.kinded(Kind::Module))
    }

    pub(crate) fn plain(&self) -> Item {
        let steps = self.path.iter().take_while(|step| step.mark().is_none());
        Item { krate: self.krate.clone(), path: steps.cloned().collect() }
    }

    pub(crate) fn declared(&self) -> Item {
        let modules = self.path.iter().take_while(|step| step.kind() == Kind::Module).count();
        let steps = self.path.iter().take(modules + 1).cloned();
        Item { krate: self.krate.clone(), path: steps.collect() }
    }

    pub(crate) fn under(&self) -> Option<&Item> {
        let rooted = self.path.first().and_then(|first| first.kinded(Kind::Module));
        rooted.map(|_root| self)
    }

    pub(crate) fn marks(&self) -> Vec<Mark> {
        self.path.iter().filter_map(Step::mark).collect()
    }

    pub(crate) fn reaching(&self, root: &str, modules: &[String], within: &[String]) -> Item {
        let rooted = [Step::of(Kind::Module, root)];
        let inside = modules.iter().map(|module| Step::of(Kind::Module, module));
        let named = within.split_last().map_or_default(|(last, earlier)| {
            let under = earlier.iter().map(|step| Step::of(Kind::Term, step));
            under.chain([Step::of(self.kind(), last)]).collect::<Vec<Step>>()
        });
        Item { krate: self.krate.clone(), path: rooted.into_iter().chain(inside).chain(named).collect() }
    }

    pub(crate) fn inside(&self) -> Vec<String> {
        let within = self.path.split_first().map_or_default(|(_root, within)| within.to_vec());
        let modules = within.iter().take_while(|step| step.kind() == Kind::Module);
        modules.map(|step| step.shown().to_owned()).collect()
    }

    pub(crate) fn spelled(&self, grain: Grain) -> Vec<String> {
        let steps = match grain {
            Grain::Whole => self.path.clone(),
            Grain::Rooted => self.path.split_first().map_or_default(|(_root, within)| within.to_vec()),
        };
        steps.iter().map(|step| step.shown().to_owned()).collect()
    }
}

impl Written {
    pub(crate) const CRATE: &'static str = "crate";
    pub(crate) const PARENT: &'static str = "super";
    pub(crate) const OWN: &'static str = "self";

    pub(crate) fn of(names: Vec<String>, writing: Writing) -> Written {
        Written { names, writing }
    }

    pub(crate) fn spelling(rooting: Rooting, segments: &[String], from: &[String]) -> Option<Written> {
        match rooting {
            Rooting::Global => Some(Written::of(segments.to_vec(), Writing::Global)),
            Rooting::Relative => match segments.split_first() {
                Some((first, rest)) if first == Written::CRATE => Some(Written::of(rest.to_vec(), Writing::Rooted)),
                Some((first, rest)) if first == Written::OWN => {
                    Some(Written::of(from.iter().chain(rest).cloned().collect(), Writing::Rooted))
                }
                Some((first, _)) if first == Written::PARENT => {
                    let climbed = segments.iter().take_while(|segment| *segment == Written::PARENT).count();
                    from.len().checked_sub(climbed).map(|kept| {
                        let base = from.iter().take(kept);
                        let names = base.chain(segments.iter().skip(climbed)).cloned().collect();
                        Written::of(names, Writing::Rooted)
                    })
                }
                Some(_) => Some(Written::of(segments.to_vec(), Writing::Below)),
                None => None,
            },
        }
    }

    pub(crate) fn item(&self, kind: Kind, krate: &str) -> Item {
        Item::of(kind, krate, &self.names)
    }

    pub(crate) fn longer(&self, tail: &[String]) -> Written {
        let names = self.names.iter().chain(tail).cloned().collect();
        Written { names, writing: self.writing }
    }
}

impl Anchor {
    pub(crate) fn writing(self) -> Option<Writing> {
        match self {
            Anchor::Written(writing) => Some(writing),
            Anchor::Known => None,
        }
    }
}

impl Relation {
    pub(crate) fn keyed(self) -> Relation {
        match self {
            Relation::Names(_anchor) => Relation::Names(Anchor::Known),
            Relation::Binds(_anchor) => Relation::Binds(Anchor::Known),
            Relation::Fills(_anchor) => Relation::Fills(Anchor::Known),
            Relation::Declares
            | Relation::Exports
            | Relation::Mentions
            | Relation::Calls
            | Relation::Implements
            | Relation::Builds
            | Relation::Returns
            | Relation::Holds
            | Relation::Situates => self,
        }
    }

    pub(crate) fn anchoring(self, anchor: Anchor) -> Relation {
        match self {
            Relation::Names(_stated) => Relation::Names(anchor),
            Relation::Binds(_stated) => Relation::Binds(anchor),
            Relation::Fills(_stated) => Relation::Fills(anchor),
            Relation::Declares
            | Relation::Exports
            | Relation::Mentions
            | Relation::Calls
            | Relation::Implements
            | Relation::Builds
            | Relation::Returns
            | Relation::Holds
            | Relation::Situates => self,
        }
    }

    pub(crate) fn anchor(self) -> Option<Anchor> {
        match self {
            Relation::Names(anchor) | Relation::Binds(anchor) | Relation::Fills(anchor) => Some(anchor),
            Relation::Declares
            | Relation::Exports
            | Relation::Mentions
            | Relation::Calls
            | Relation::Implements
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

impl Receiver {
    pub(crate) fn mark(self) -> Mark {
        match self {
            Receiver::Consumed => Mark::Consumed,
            Receiver::Observed => Mark::Observed,
            Receiver::Transitioned => Mark::Transitioned,
            Receiver::Detached => Mark::Detached,
        }
    }
}

impl Mutability {
    pub(crate) fn mark(self) -> Mark {
        match self {
            Mutability::Mutable => Mark::Mutated,
            Mutability::Shared => Mark::Borrowed,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

    pub(crate) fn mark(self) -> Mark {
        match self {
            Read::Shipped => Mark::Shipped,
            Read::Tests => Mark::Tests,
            Read::Elsewhere => Mark::Elsewhere,
        }
    }

    pub(crate) fn situating(item: &Item) -> Option<Read> {
        let every = [Read::Shipped, Read::Tests, Read::Elsewhere];
        every.into_iter().find(|read| item.holds(read.mark()).is_some())
    }
}

impl Claims {
    pub(crate) fn of(held: impl IntoIterator<Item = Claim>) -> Claims {
        Claims { held: held.into_iter().collect() }
    }

    pub(crate) fn held(&self) -> impl Iterator<Item = &Claim> {
        self.held.iter()
    }

    pub(crate) fn into_held(self) -> Vec<Claim> {
        self.held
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
        let placed = Item::marked(krate, read.mark());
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
        Arc::new(Location::from(self.file.read()))
    }

    pub(crate) fn situation(&self) -> Read {
        let mut stated = self.claims.stated(Relation::Situates);
        stated.find_map(|claim| Read::situating(&claim.object)).unwrap_or(Read::Elsewhere)
    }

    pub(crate) fn krate(&self) -> &str {
        let mut stated = self.claims.stated(Relation::Situates);
        stated.find_map(|claim| claim.subject.kinded(Kind::File)).map_or("", |file| file.krate.read())
    }

    pub(crate) fn compiled(&self) -> Option<&Item> {
        let mut stated = self.claims.stated(Relation::Situates);
        stated.find_map(|claim| claim.object.kinded(Kind::Crate))
    }
}
