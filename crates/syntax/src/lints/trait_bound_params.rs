use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::claims::{Kind, Mark, Step};
use crate::finding::Finding;
use crate::resolved::{Id, Member, Resolved, Slot};
use crate::rule::Rule;
use crate::workspace::Package;

#[derive(Debug, Default)]
pub(crate) struct TraitBoundParams;

#[derive(strum::Display, strum::EnumMessage, Clone, Copy, Debug)]
enum Narrow<'graph> {
    #[strum(
        to_string = "{named}: {held} offers only {colour}'s methods",
        message = "take impl Trait or T: Trait, so the edge is the trait"
    )]
    Parameter { named: &'graph str, held: &'graph str, colour: &'graph str },
}

impl TraitBoundParams {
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
        let taken = self.graph.bearing(member.method, None);
        let only = taken.filter_map(|slot| {
            let head = slot.head()?;
            Some(self.finding(head, *self.sole.get(&head)?, slot))
        });
        only.collect()
    }

    fn finding(&self, head: Id, colour: Id, slot: &Slot) -> Finding {
        let item = self.graph.item(slot.held);
        let local = item.steps().iter().find(|step| step.kinded(|kind| kind == Kind::Local));
        let narrow = Narrow::Parameter {
            named: local.map_or(item.shown(), Step::shown),
            held: self.graph.item(head).shown(),
            colour: self.graph.item(colour).shown(),
        };
        slot.line.found(&narrow).in_file(Rule::TraitBoundParams, &self.graph.filing(slot.file).path)
    }
}
