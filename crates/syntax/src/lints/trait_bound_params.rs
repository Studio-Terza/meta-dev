use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use file_ports::Text;

use crate::claims::{Kind, Mark};
use crate::finding::Finding;
use crate::program::Program;
use crate::resolved::{Author, Id, Member, Resolved, Slot};
use crate::rule::Rule;
use crate::workspace::Package;

#[derive(strum::Display, strum::EnumMessage, Clone, Debug)]
enum Narrow {
    #[strum(
        to_string = "{named}: {held} offers only {colour}'s methods",
        message = "take impl Trait or T: Trait, so the edge is the trait"
    )]
    Parameter { named: Text, held: Text, colour: Text },
}

#[derive(Debug)]
pub(crate) struct TraitBoundParams<'held> {
    graph: &'held Resolved,
    sole: BTreeMap<Id, Id>,
}

impl<'held> TraitBoundParams<'held> {
    pub(crate) fn judged(program: &'held Program, _: &[Arc<Package>]) -> Vec<Finding> {
        let graph = &program.graph;
        let owners =
            graph.owners().filter_map(|owned| Some((owned.owner, TraitBoundParams::sole(graph, owned.members)?)));
        TraitBoundParams { graph, sole: owners.collect() }.found()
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
        let bound = worn?;
        let (sole, named) = bound.split_first()?;
        named.iter().all(|held| graph.author(*held) == Author::Ours).then_some(*sole)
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

    fn finding(&self, narrowed: Id, sole: Id, slot: &Slot) -> Finding {
        let shown = |end: Id| Text::from(self.graph.item(end));
        let item = self.graph.item(slot.held);
        let local = item.steps().iter().rev().find(|step| matches!(Kind::from(*step), Kind::Local | Kind::Shape));
        let named = local.map_or_default(Text::told);
        let narrow = Narrow::Parameter { named, held: shown(narrowed), colour: shown(sole) };
        slot.line.found(&narrow).in_file(Rule::TraitBoundParams, &self.graph.filing(slot.file).path)
    }
}
