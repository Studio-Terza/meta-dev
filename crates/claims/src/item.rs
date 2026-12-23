use std::iter;
use std::sync::Arc;

use file_ports::Text;
use json_derive::Ours;
use number_ports::Ordinal;

use crate::known::Known;
use crate::line::Line;
use crate::named::Named;

#[derive(serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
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
    Data,
    Shape,
    Meta,
}

#[derive(
    strum::Display, Ours, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Deserialize, serde::Serialize,
)]
#[strum(serialize_all = "kebab-case")]
#[serde(rename_all = "kebab-case")]
pub enum Mark {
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
    Written,
}

#[derive(strum::Display, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Step {
    #[strum(to_string = "{name}")]
    Named { kind: Kind, name: Named },
    #[strum(to_string = "{0}")]
    Marked(Mark),
    #[strum(to_string = "a pattern")]
    Spot(Ordinal),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Along {
    Above,
    Within,
    Apart,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Item {
    krate: Named,
    path: Arc<[Step]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Node<'held> {
    krate: &'held Named,
    path: &'held [Step],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kin {
    Own,
    Foreign,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grain {
    Whole,
    Rooted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trim {
    Unmarked,
    Declared,
}

#[derive(serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Writing {
    Rooted,
    Below,
    Global,
}

#[derive(serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Anchor {
    Written { writing: Writing, opened: Ordinal },
    Known,
}

#[derive(serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Relation {
    Declares,
    Exports,
    Holds,
    Implements(Anchor),
    Names(Anchor),
    Binds(Anchor),
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Claim {
    pub subject: Item,
    pub relation: Relation,
    pub object: Item,
    pub line: Line,
}

impl Step {
    #[must_use]
    pub fn of(kind: Kind, name: &Named) -> Step {
        Step::Named { kind, name: name.clone() }
    }

    #[must_use]
    pub fn mark(&self) -> Option<Mark> {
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
        shown.map_or_else(|| Text::from(&item.krate), Text::told)
    }
}

impl Item {
    #[must_use]
    pub fn krate(krate: Named) -> Item {
        Item { krate, path: iter::empty().collect() }
    }

    #[must_use]
    pub fn packaged(name: &Text) -> Item {
        Item::krate(Named::told(&Text::identifier(name)))
    }

    #[must_use]
    pub fn standard() -> Item {
        Item::krate(Named::told(&Known::Std))
    }

    #[must_use]
    pub fn preluded(step: Step) -> Item {
        Item::standard().stepping([Step::Marked(Mark::Prelude), step])
    }

    #[must_use]
    pub fn below(&self, kind: Kind, path: &[Named]) -> Item {
        let within = path.split_last().map(|(last, under)| {
            let steps = under.iter().map(|step| Step::of(Kind::Module, step));
            steps.chain([Step::of(kind, last)]).collect::<Vec<Step>>()
        });
        self.stepping(within.unwrap_or_default())
    }

    #[must_use]
    pub fn mark(&self) -> Option<Mark> {
        self.path.last().and_then(Step::mark)
    }

    #[must_use]
    pub fn shaping(&self) -> Option<&Step> {
        match &*self.path {
            [.., shape @ (Step::Spot(_) | Step::Marked(_))] | [.., shape @ (Step::Spot(_) | Step::Marked(_)), _] => {
                Some(shape)
            }
            _named => None,
        }
    }

    #[must_use]
    pub fn along(&self, path: &[Named]) -> Along {
        let named = |step: &Step, other: &Named| matches!(step, Step::Named { name, .. } if name == other);
        match path.split_first() {
            Some((krate, below))
                if self.krate == *krate && self.path.iter().zip(below).all(|(at, to)| named(at, to)) =>
            {
                if self.path.len() < below.len() { Along::Above } else { Along::Within }
            }
            Some(_) | None => Along::Apart,
        }
    }

    #[must_use]
    pub fn parameter(at: Ordinal) -> Item {
        Item::preluded(Step::of(Kind::Local, &Named::told(&at)))
    }

    #[must_use]
    pub fn kind(&self) -> Kind {
        self.path.last().map_or(Kind::Crate, Kind::from)
    }

    #[must_use]
    pub fn steps(&self) -> &[Step] {
        &self.path
    }

    #[must_use]
    pub fn crated(&self, grain: Grain) -> Item {
        let kept = match grain {
            Grain::Whole => None,
            Grain::Rooted => self.path.first().cloned(),
        };
        Item { krate: self.krate.clone(), path: kept.into_iter().collect() }
    }

    #[must_use]
    pub fn kin(&self, other: &Item) -> Kin {
        if other.krate == self.krate { Kin::Own } else { Kin::Foreign }
    }

    #[must_use]
    pub fn marking(&self, mark: Mark) -> Item {
        self.stepping([Step::Marked(mark)])
    }

    #[must_use]
    pub fn stepping(&self, deeper: impl IntoIterator<Item = Step>) -> Item {
        let steps = self.path.iter().cloned().chain(deeper);
        Item { krate: self.krate.clone(), path: steps.collect() }
    }

    #[must_use]
    pub fn node(&self, trim: Trim) -> Node<'_> {
        let ending = match trim {
            Trim::Unmarked => self.path.iter().position(|step| step.mark().is_some()),
            Trim::Declared => self.path.iter().position(|step| Kind::from(step) != Kind::Module),
        };
        let kept = ending.and_then(|at| match trim {
            Trim::Unmarked => self.path.get(..at),
            Trim::Declared => self.path.get(..=at),
        });
        Node { krate: &self.krate, path: kept.unwrap_or(&self.path) }
    }

    #[must_use]
    pub fn trimmed(&self, trim: Trim) -> Item {
        Item::from(self.node(trim))
    }

    #[must_use]
    pub fn housed(&self, home: &Item) -> Item {
        let owner = self.node(Trim::Declared).path.len();
        home.stepping(self.path.iter().skip(owner).cloned())
    }

    #[must_use]
    pub fn marks(&self) -> Vec<Mark> {
        self.path.iter().filter_map(Step::mark).collect()
    }

    #[must_use]
    pub fn inside(&self) -> Vec<Named> {
        let below = self.path.split_first().into_iter().flat_map(|(_root, below)| below);
        below.take_while(|step| Kind::from(*step) == Kind::Module).map(Named::from).collect()
    }

    #[must_use]
    pub fn spelled(&self, grain: Grain) -> Vec<Named> {
        let steps = match (grain, self.path.split_first()) {
            (Grain::Rooted, Some((_root, below))) => below,
            (Grain::Rooted, None) | (Grain::Whole, _) => &*self.path,
        };
        steps.iter().map(Named::from).collect()
    }
}

impl From<Node<'_>> for Item {
    fn from(node: Node<'_>) -> Item {
        Item { krate: node.krate.clone(), path: node.path.iter().cloned().collect() }
    }
}

impl Node<'_> {
    #[must_use]
    pub fn kin(self, other: Node<'_>) -> Kin {
        if other.krate == self.krate { Kin::Own } else { Kin::Foreign }
    }

    #[must_use]
    pub fn kind(&self) -> Kind {
        self.path.last().map_or(Kind::Crate, Kind::from)
    }
}

impl From<&Step> for Named {
    fn from(step: &Step) -> Named {
        match step {
            Step::Named { name, .. } => name.clone(),
            Step::Marked(_) | Step::Spot(_) => Named::told(step),
        }
    }
}

impl From<&Item> for Named {
    fn from(item: &Item) -> Named {
        item.path.last().map_or_else(|| item.krate.clone(), Named::from)
    }
}

impl Relation {
    #[must_use]
    pub fn anchoring(self, anchor: Anchor) -> Relation {
        match self {
            Relation::Names(_stated) => Relation::Names(anchor),
            Relation::Binds(_stated) => Relation::Binds(anchor),
            Relation::Implements(_stated) => Relation::Implements(anchor),
            Relation::Declares | Relation::Exports | Relation::Holds => self,
        }
    }

    #[must_use]
    pub fn anchor(self) -> Option<Anchor> {
        match self {
            Relation::Names(anchor) | Relation::Binds(anchor) | Relation::Implements(anchor) => Some(anchor),
            Relation::Declares | Relation::Exports | Relation::Holds => None,
        }
    }
}

impl Claim {
    #[must_use]
    pub fn new(subject: Item, relation: Relation, object: Item, line: Line) -> Claim {
        Claim { subject, relation, object, line }
    }
}
