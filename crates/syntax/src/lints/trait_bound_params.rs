use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::afforded::{Afforded, Member, Taking};
use crate::claims::{Claims, Kind, Mark, Step};
use crate::finding::{Finding, Findings, Found};
use crate::hooks::Hooks;
use crate::lint::{Graph, Lint};
use crate::resolved::{Id, Resolved};
use crate::source::Source;
use crate::workspace::Package;

#[derive(Debug, Default)]
pub(crate) struct TraitBoundParams;

impl TraitBoundParams {
    const FIX: &'static str = "take impl Trait or T: Trait, so the edge is the trait";
}

impl Hooks for TraitBoundParams {}

impl<'file> Lint<'file> for TraitBoundParams {
    const HEADLINE: &'static str = "an edge that needs only a trait takes a generic: a parameter whose type offers only one trait's methods is bounded by that trait";

    type Fact = Findings;

    fn new(_: &'file Source) -> TraitBoundParams {
        TraitBoundParams
    }

    fn fact(self, _: &'file Source) -> Findings {
        Findings::default()
    }
}

impl<'file> Graph<'file> for TraitBoundParams {
    fn claimed(&self, _source: &'file Source) -> Claims {
        Claims::of([])
    }

    fn judged(resolved: &Resolved, _: &[Arc<Package>]) -> Vec<Finding> {
        Bound::of(&Afforded::of(resolved)).found()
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
        found.in_file(<TraitBoundParams as Lint<'_>>::HEADLINE, &taking.path)
    }
}
