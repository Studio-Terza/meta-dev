use std::collections::BTreeSet;
use std::sync::Arc;

use file_ports::Text;

use crate::finding::Finding;
use crate::program::Program;
use crate::resolved::{Id, Member, Resolved};
use crate::rule::Rule;
use crate::workspace::Package;

#[derive(Debug)]
pub(crate) struct NoSpills;

#[derive(strum::Display, strum::EnumMessage, Clone, Debug)]
enum Spilled {
    #[strum(
        to_string = "{method} hands out {held}, the type a field of its owner holds",
        message = "move the caller's work into the type, so the field never leaves it"
    )]
    Field { method: Text, held: Text },
}

impl NoSpills {
    pub(crate) fn judged(program: &Program, _: &[Arc<Package>]) -> Vec<Finding> {
        let graph = &program.graph;
        let spilled = graph.owners().flat_map(|owned| {
            let held: Vec<BTreeSet<Id>> = graph.fields(owned.owner).map(|slot| slot.named().collect()).collect();
            let given = owned.members.iter().filter_map(|member| Some((graph.given(member.method)?, member)));
            let spilling = given.filter(|(slot, _member)| held.contains(&slot.named().collect()));
            let found = spilling.filter_map(|(slot, member)| Some(NoSpills::finding(graph, slot.head()?, member)));
            found.collect::<Vec<Finding>>()
        });
        spilled.collect()
    }

    fn finding(graph: &Resolved, spilt: Id, member: &Member) -> Finding {
        let shown = |end: Id| Text::from(graph.item(end));
        let spilled = Spilled::Field { method: shown(member.method), held: shown(spilt) };
        member.line.found(&spilled).in_file(Rule::NoSpills, &graph.filing(member.file).path)
    }
}
