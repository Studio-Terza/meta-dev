use std::cmp::Ordering;
use std::{fmt, iter};

use file_ports::Text;
use json_derive::Ours;
use number_ports::Ordinal;

use crate::finding::Line;
use crate::known::Known;
use crate::named::{Named, Shared};
use crate::spelling::{Rooting, Spelling};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Kind {
    Crate,
    Module,
    Type,
    Trait,
    Macro,
    Term,
    Local,
    Program,
    Protocol,
    Query,
    Shape,
    Meta,
}

#[derive(strum::Display, Ours, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
#[strum(serialize_all = "kebab-case")]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Mark {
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
    Bounded,
    Prelude,
    Marker,
    Renaming,
    Tested,
    Expanding,
    Deriving,
    Quoted,
}

#[derive(strum::Display, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Step {
    #[strum(to_string = "{name}")]
    Named { kind: Kind, name: Named },
    #[strum(to_string = "{0}")]
    Marked(Mark),
    #[strum(to_string = "a pattern")]
    Spot(Ordinal),
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Item {
    krate: Named,
    path: Shared<[Step]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Node<'held> {
    krate: &'held Named,
    path: &'held [Step],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kin {
    Own,
    Foreign,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Grain {
    Whole,
    Rooted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Trim {
    Unmarked,
    Declared,
    Housed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Writing {
    Rooted,
    Below,
    Global,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Anchor {
    Written(Writing),
    Known,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Relation {
    Declares,
    Exports,
    Holds,
    Implements(Anchor),
    Names(Anchor),
    Binds(Anchor),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Written {
    pub names: Vec<Named>,
    pub writing: Writing,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Claim {
    pub subject: Item,
    pub relation: Relation,
    pub object: Item,
    pub line: Line,
}

impl Step {
    pub(crate) fn of(kind: Kind, name: &Named) -> Step {
        Step::Named { kind, name: name.clone() }
    }

    pub(crate) fn mark(&self) -> Option<Mark> {
        match self {
            Step::Marked(held) => Some(*held),
            Step::Named { .. } | Step::Spot(_) => None,
        }
    }
}

impl From<&Step> for Kind {
    fn from(step: &Step) -> Kind {
        match step {
            Step::Named { kind, .. } => *kind,
            Step::Marked(_) => Kind::Meta,
            Step::Spot(_) => Kind::Shape,
        }
    }
}

impl From<&Item> for Text {
    fn from(item: &Item) -> Text {
        let mut inside = item.path.iter();
        let shown = match item.kind() {
            Kind::Term | Kind::Module => item.path.last(),
            _node => inside.find(|step| !matches!(Kind::from(*step), Kind::Module | Kind::Meta)),
        };
        shown.map_or_else(|| Text::told(&item.krate), Text::told)
    }
}

impl Item {
    pub(crate) fn krate(name: &(impl fmt::Display + ?Sized)) -> Item {
        let spelled: String = name.to_string().chars().map(|letter| if letter == '-' { '_' } else { letter }).collect();
        Item { krate: Named::from(spelled.as_str()), path: iter::empty().collect() }
    }

    pub(crate) fn standard() -> Item {
        Item::krate("std")
    }

    pub(crate) fn preluded(step: Step) -> Item {
        Item::standard().stepping([Step::Marked(Mark::Prelude), step])
    }

    pub(crate) fn below(&self, kind: Kind, path: &[Named]) -> Item {
        let within = path.split_last().map(|(last, under)| {
            let steps = under.iter().map(|step| Step::of(Kind::Module, step));
            steps.chain([Step::of(kind, last)]).collect::<Vec<Step>>()
        });
        self.stepping(within.unwrap_or_default())
    }

    pub(crate) fn mark(&self) -> Option<Mark> {
        self.path.last().and_then(Step::mark)
    }

    pub(crate) fn shaping(&self) -> Option<&Step> {
        self.path.iter().rev().take(2).find(|step| matches!(step, Step::Spot(_) | Step::Marked(_)))
    }

    pub(crate) fn along(&self, path: &[Named]) -> Option<Ordering> {
        let named = |step: &'_ Step, other: &Named| match step {
            Step::Named { name, .. } => name == other,
            Step::Marked(_) | Step::Spot(_) => false,
        };
        let (krate, below) = path.split_first()?;
        let agreeing = self.krate == *krate && self.path.iter().zip(below).all(|(step, other)| named(step, other));
        agreeing.then(|| self.path.len().cmp(&below.len()))
    }

    pub(crate) fn parameter(at: Ordinal) -> Item {
        Item::preluded(Step::of(Kind::Local, &Named::from(at.to_string().as_str())))
    }

    pub(crate) fn kind(&self) -> Kind {
        self.path.last().map_or(Kind::Crate, Kind::from)
    }

    pub(crate) fn steps(&self) -> &[Step] {
        &self.path
    }

    pub(crate) fn crated(&self, grain: Grain) -> Item {
        let kept = match grain {
            Grain::Whole => None,
            Grain::Rooted => self.path.first().cloned(),
        };
        Item { krate: self.krate.clone(), path: kept.into_iter().collect() }
    }

    pub(crate) fn kin(&self, other: &Item) -> Kin {
        if other.krate == self.krate { Kin::Own } else { Kin::Foreign }
    }

    pub(crate) fn marking(&self, mark: Mark) -> Item {
        self.stepping([Step::Marked(mark)])
    }

    pub(crate) fn stepping(&self, deeper: impl IntoIterator<Item = Step>) -> Item {
        let steps = self.path.iter().cloned().chain(deeper);
        Item { krate: self.krate.clone(), path: steps.collect() }
    }

    pub(crate) fn node(&self, trim: Trim) -> Node<'_> {
        let modules = || self.path.iter().take_while(|step| Kind::from(*step) == Kind::Module).count();
        let kept = match trim {
            Trim::Unmarked => self.path.iter().take_while(|step| step.mark().is_none()).count(),
            Trim::Declared => modules() + 1,
            Trim::Housed => modules(),
        };
        Node { krate: &self.krate, path: self.path.get(..kept).unwrap_or(&self.path) }
    }

    pub(crate) fn trimmed(&self, trim: Trim) -> Item {
        Item::from(self.node(trim))
    }

    pub(crate) fn housed(&self, home: &Item) -> Item {
        let owner = self.node(Trim::Declared).path.len();
        home.stepping(self.path.iter().skip(owner).cloned())
    }

    pub(crate) fn marks(&self) -> Vec<Mark> {
        self.path.iter().filter_map(Step::mark).collect()
    }

    pub(crate) fn inside(&self) -> Vec<Named> {
        let within = self.path.iter().skip(1).take_while(|step| Kind::from(*step) == Kind::Module);
        within.map(Named::from).collect()
    }

    pub(crate) fn spelled(&self, grain: Grain) -> Vec<Named> {
        let above = match grain {
            Grain::Whole => 0,
            Grain::Rooted => 1,
        };
        self.path.iter().skip(above).map(Named::from).collect()
    }
}

impl From<Node<'_>> for Item {
    fn from(node: Node<'_>) -> Item {
        Item { krate: node.krate.clone(), path: node.path.iter().cloned().collect() }
    }
}

impl Node<'_> {
    pub(crate) fn kin(self, other: Node<'_>) -> Kin {
        if other.krate == self.krate { Kin::Own } else { Kin::Foreign }
    }

    pub(crate) fn kind(&self) -> Kind {
        self.path.last().map_or(Kind::Crate, Kind::from)
    }
}

impl From<&Step> for Named {
    fn from(step: &Step) -> Named {
        match step {
            Step::Named { name, .. } => name.clone(),
            Step::Marked(_) | Step::Spot(_) => Named::from(step.to_string().as_str()),
        }
    }
}

impl From<&Item> for Named {
    fn from(item: &Item) -> Named {
        item.path.last().map_or_else(|| item.krate.clone(), Named::from)
    }
}

impl Written {
    pub(crate) fn of(names: Vec<Named>, writing: Writing) -> Written {
        Written { names, writing }
    }

    pub(crate) fn spelling(spelling: &Spelling, from: &[Named]) -> Option<Written> {
        let segments = &spelling.names;
        let above = |named: &&Named| named.known() == Some(Known::Super);
        match (spelling.rooting, segments.split_first()) {
            (Rooting::Global, _) => Some(Written::of(segments.clone(), Writing::Global)),
            (Rooting::Relative, None) => None,
            (Rooting::Relative, Some((first, rest))) => match first.known() {
                Some(Known::Crate) => Some(Written::of(rest.to_vec(), Writing::Rooted)),
                Some(Known::Own) => Some(Written::of(from.iter().chain(rest).cloned().collect(), Writing::Rooted)),
                Some(Known::Super) => {
                    let climbed = segments.iter().take_while(above).count();
                    from.len().checked_sub(climbed).map(|kept| {
                        let base = from.iter().take(kept);
                        let names = base.chain(segments.iter().skip(climbed)).cloned().collect();
                        Written::of(names, Writing::Rooted)
                    })
                }
                _named => Some(Written::of(segments.clone(), Writing::Below)),
            },
        }
    }

    pub(crate) fn longer(&self, tail: &[Named]) -> Written {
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
    pub(crate) fn anchoring(self, anchor: Anchor) -> Relation {
        match self {
            Relation::Names(_stated) => Relation::Names(anchor),
            Relation::Binds(_stated) => Relation::Binds(anchor),
            Relation::Implements(_stated) => Relation::Implements(anchor),
            Relation::Declares | Relation::Exports | Relation::Holds => self,
        }
    }

    pub(crate) fn anchor(self) -> Option<Anchor> {
        match self {
            Relation::Names(anchor) | Relation::Binds(anchor) | Relation::Implements(anchor) => Some(anchor),
            Relation::Declares | Relation::Exports | Relation::Holds => None,
        }
    }
}

impl Claim {
    pub(crate) fn new(subject: Item, relation: Relation, object: Item, line: Line) -> Claim {
        Claim { subject, relation, object, line }
    }
}
