use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::afforded::{Afforded, Member, Taking};
use crate::claims::{Kind, Mark, Step};
use crate::finding::{Finding, Found};
use crate::resolved::Id;
use crate::workspace::Package;

#[derive(Debug, Default)]
pub(crate) struct TraitBoundParams;

impl TraitBoundParams {
    pub(crate) const HEADLINE: &'static str = "an edge that needs only a trait takes a generic: a parameter whose type offers only one trait's methods is bounded by that trait";

    const FIX: &'static str = "take impl Trait or T: Trait, so the edge is the trait";

    pub(crate) fn judged(afforded: &Afforded<'_>, _: &[Arc<Package>]) -> Vec<Finding> {
        Bound::of(afforded).found()
    }
}

#[derive(Debug)]
struct Bound<'held> {
    afforded: &'held Afforded<'held>,
    sole: BTreeMap<Id, Id>,
}

impl<'held> Bound<'held> {
    fn of(afforded: &'held Afforded<'held>) -> Bound<'held> {
        let owners = afforded.owners().filter_map(|owned| Some((owned.owner, Bound::sole(afforded, owned.members)?)));
        Bound { afforded, sole: owners.collect() }
    }

    fn sole(afforded: &Afforded<'_>, members: &[Member]) -> Option<Id> {
        let borne = members.iter().filter(|member| {
            let held = afforded.borne(member.method);
            held.is_some_and(|mark| mark.holds(Mark::Detached).is_none())
        });
        let offered: BTreeSet<Option<Vec<Id>>> = borne.map(|member| afforded.colour(member.method)).collect();
        let worn = match offered.len() {
            1 => offered.into_iter().next(),
            _mixed => None,
        }?;
        worn?.first().copied()
    }

    fn found(&self) -> Vec<Finding> {
        let inherent = self.afforded.owners().flat_map(|owned| owned.members.iter());
        let shown = inherent.filter(|member| self.afforded.colour(member.method).is_none());
        shown.flat_map(|member| self.taking(member)).collect()
    }

    fn taking(&self, member: &Member) -> Vec<Finding> {
        let taken = self.afforded.taking(member.method);
        let only = taken.filter_map(|taking| {
            let head = self.afforded.heading(member.method, taking.taken)?;
            let colour = self.sole.get(&head)?;
            Some(self.finding(taking.taken, head, *colour, taking))
        });
        only.collect()
    }

    fn finding(&self, taken: Id, head: Id, colour: Id, taking: &Taking) -> Finding {
        let resolved = self.afforded.resolved();
        let item = resolved.item(taken);
        let local = item.steps().iter().find_map(|step| step.kinded(Kind::Local));
        let named = local.map_or(item.shown(), Step::shown);
        let problem = format_args!(
            "{named}: {} offers only {}'s methods",
            resolved.item(head).shown(),
            resolved.item(colour).shown()
        );
        let found = Found::at(taking.line, problem, TraitBoundParams::FIX);
        found.in_file(TraitBoundParams::HEADLINE, &taking.path)
    }
}
