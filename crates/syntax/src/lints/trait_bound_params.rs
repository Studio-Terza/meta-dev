use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::claims::{Kind, Mark, Step};
use crate::finding::Finding;
use crate::resolved::{Id, Member, Resolved, Taking};
use crate::workspace::Package;

#[derive(Debug, Default)]
pub(crate) struct TraitBoundParams;

impl TraitBoundParams {
    pub(crate) const HEADLINE: &'static str = "an edge that needs only a trait takes a generic: a parameter whose type offers only one trait's methods is bounded by that trait";

    const FIX: &'static str = "take impl Trait or T: Trait, so the edge is the trait";

    pub(crate) fn judged(graph: &Resolved, _: &[Arc<Package>]) -> Vec<Finding> {
        Bound::of(graph).found()
    }
}

#[derive(Debug)]
struct Bound<'held> {
    graph: &'held Resolved,
    sole: BTreeMap<Id, Id>,
}

impl<'held> Bound<'held> {
    fn of(graph: &'held Resolved) -> Bound<'held> {
        let owners = graph.owners().filter_map(|owned| Some((owned.owner, Bound::sole(graph, owned.members)?)));
        Bound { graph, sole: owners.collect() }
    }

    fn sole(graph: &Resolved, members: &[Member]) -> Option<Id> {
        let borne = members
            .iter()
            .filter(|member| graph.receiver(member.method).is_some_and(|receiver| receiver != Mark::Detached));
        let offered: BTreeSet<Option<Vec<Id>>> = borne.map(|member| graph.colour(member.method)).collect();
        let worn = match offered.len() {
            1 => offered.into_iter().next(),
            _mixed => None,
        }?;
        worn?.first().copied()
    }

    fn found(&self) -> Vec<Finding> {
        let inherent = self.graph.owners().flat_map(|owned| owned.members.iter());
        let shown = inherent.filter(|member| self.graph.colour(member.method).is_none());
        shown.flat_map(|member| self.taking(member)).collect()
    }

    fn taking(&self, member: &Member) -> Vec<Finding> {
        let taken = self.graph.taking(member.method);
        let only = taken.filter_map(|taking| {
            let head = self.graph.heading(member.method, taking.taken)?;
            let colour = self.sole.get(&head)?;
            Some(self.finding(taking.taken, head, *colour, taking))
        });
        only.collect()
    }

    fn finding(&self, taken: Id, head: Id, colour: Id, taking: &Taking) -> Finding {
        let item = self.graph.item(taken);
        let local = item.steps().iter().find_map(|step| step.kinded(Kind::Local));
        let named = local.map_or(item.shown(), Step::shown);
        let problem = format_args!(
            "{named}: {} offers only {}'s methods",
            self.graph.item(head).shown(),
            self.graph.item(colour).shown()
        );
        let found = taking.line.found(problem, TraitBoundParams::FIX);
        found.in_file(TraitBoundParams::HEADLINE, &self.graph.filing(taking.file).path)
    }
}
