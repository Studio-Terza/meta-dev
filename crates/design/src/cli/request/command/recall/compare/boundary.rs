use std::collections::BTreeSet;

use design_messages::Quote;
use newtype::{Ours, Wrapping};
use transcript_ports::{Body, Instant, Uuid};

use super::super::super::hook::answers::{Answers, Unread};
use super::super::super::hook::tree::Census;
use crate::cli::{Count, Permille};

#[derive(Ours, Debug, serde::Serialize)]
pub struct Showing {
    unread: Unread,
    bearing: Vec<Quote>,
    beside: Vec<Quote>,
}

#[derive(Ours, Debug, serde::Serialize)]
pub struct Stopped {
    at: Instant,
    said: Body,
    single: Showing,
    tree: Showing,
}

#[derive(Ours, Debug, serde::Serialize)]
struct Summed {
    shown: Count,
    bearing: Count,
    precision: Permille,
    unread: Unread,
}

#[derive(Ours, Debug, serde::Serialize)]
pub struct Comparison {
    cases: Count,
    census: Census,
    single: Summed,
    tree: Summed,
    stops: Vec<Stopped>,
}

impl Showing {
    pub fn of(answers: Answers, bearers: &BTreeSet<Uuid>, judging: Unread) -> Showing {
        let (bearing, beside): (Vec<Quote>, Vec<Quote>) =
            answers.quotes().iter().cloned().partition(|quote| bearers.contains(AsRef::<Uuid>::as_ref(quote)));
        Showing { unread: answers.parts().unread.plus(judging), bearing, beside }
    }

    #[must_use]
    pub fn and(self, grafted: Unread) -> Showing {
        Showing { unread: self.unread.plus(grafted), ..self }
    }
}

impl Stopped {
    pub fn new(at: Instant, said: Body, single: Showing, tree: Showing) -> Stopped {
        Stopped { at, said, single, tree }
    }
}

impl Summed {
    fn of<'stops>(shown: impl Iterator<Item = &'stops Showing>) -> Summed {
        let zero = Summed {
            shown: Count::new(0),
            bearing: Count::new(0),
            precision: Permille::new(0),
            unread: Unread::none(),
        };
        let add = |left: Count, right: usize| Count::new(left.into_inner().saturating_add(right));
        let summed = shown.fold(zero, |sum, each| Summed {
            shown: add(sum.shown, each.bearing.len().saturating_add(each.beside.len())),
            bearing: add(sum.bearing, each.bearing.len()),
            unread: sum.unread.plus(each.unread),
            ..sum
        });
        Summed { precision: Permille::of(summed.bearing, summed.shown), ..summed }
    }
}

impl Comparison {
    pub fn of(census: Census, stops: Vec<Stopped>) -> Comparison {
        Comparison {
            cases: Count::new(stops.len()),
            census,
            single: Summed::of(stops.iter().map(|stop| &stop.single)),
            tree: Summed::of(stops.iter().map(|stop| &stop.tree)),
            stops,
        }
    }
}
