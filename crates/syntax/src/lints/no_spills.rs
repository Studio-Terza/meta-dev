use std::collections::BTreeSet;
use std::sync::Arc;

use crate::claims::Mark;
use crate::finding::Finding;
use crate::resolved::{Id, Member, Resolved};
use crate::workspace::Package;

#[derive(Debug)]
pub(crate) struct NoSpills;

impl NoSpills {
    pub(crate) const HEADLINE: &'static str =
        "no type spills its fields: no affordance of a type returns the type one of its fields holds";

    const FIX: &'static str = "move the caller's work into the type, so the field never leaves it";

    pub(crate) fn judged(graph: &Resolved, _: &[Arc<Package>]) -> Vec<Finding> {
        let spilled = graph.owners().flat_map(|owned| {
            let declared = graph.declared(owned.owner).into_iter();
            let fields = declared.flat_map(|above| graph.bearing(above, Some(Mark::Held)));
            let held: Vec<BTreeSet<Id>> = fields.map(|slot| slot.named().collect()).collect();
            let given = owned.members.iter().filter_map(|member| Some((graph.given(member.method)?, member)));
            let spilling = given.filter(|(slot, _member)| held.contains(&slot.named().collect()));
            let found = spilling.filter_map(|(slot, member)| Some(NoSpills::finding(graph, slot.head()?, member)));
            found.collect::<Vec<Finding>>()
        });
        spilled.collect()
    }

    fn finding(graph: &Resolved, head: Id, member: &Member) -> Finding {
        let problem = format_args!(
            "{} hands out {}, the type a field of its owner holds",
            graph.item(member.method).shown(),
            graph.item(head).shown()
        );
        member.line.found(problem, NoSpills::FIX).in_file(NoSpills::HEADLINE, &graph.filing(member.file).path)
    }
}
