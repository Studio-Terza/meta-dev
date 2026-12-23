use std::collections::BTreeSet;
use std::sync::Arc;

use file_ports::Text;

use crate::claims::Mark;
use crate::finding::Finding;
use crate::program::Program;
use crate::resolved::{Author, Id, Leafed, Member, Resolved, Slot, Typed};
use crate::rule::Rule;
use crate::standard::Standard;
use crate::workspace::Package;

#[derive(Debug)]
pub(crate) struct ParsedValues;

#[derive(strum::Display, strum::EnumMessage, Clone, Debug)]
enum Unparsed {
    #[strum(
        to_string = "{0} gives back the type it was given",
        message = "a check that keeps the type is a bool in disguise; answer with a type that says what was established, an enum naming the cases, or the narrower value"
    )]
    Returned(Text),
}

impl ParsedValues {
    pub(crate) fn judged(program: &Program, _: &[Arc<Package>]) -> Vec<Finding> {
        let graph = &program.graph;
        let checked = graph.owners().flat_map(|owned| {
            let own = owned.members.iter().filter(|member| graph.author(member.method) == Author::Ours);
            let given = own.filter_map(|member| Some((member, graph.given(member.method)?)));
            let same = given.filter(|(member, slot)| ParsedValues::passed(graph, owned.owner, member, slot).is_some());
            same.map(|(member, slot)| ParsedValues::finding(graph, member, slot)).collect::<Vec<Finding>>()
        });
        checked.collect()
    }

    fn passed<'graph>(
        graph: &'graph Resolved,
        owner: Id,
        member: &Member,
        given: &'graph Slot,
    ) -> Option<&'graph Typed> {
        let made = given.written.first()?;
        let inner = match made.known(graph)? {
            Standard::Optional | Standard::Outcome | Standard::Performed => made.within.first(),
            _ => None,
        };
        let marks = graph.receiver(member.method).and_then(|borne| match borne {
            Mark::Consumed => Some(Vec::new()),
            Mark::Observed => Some(vec![Mark::Borrowed]),
            Mark::Transitioned => Some(vec![Mark::Mutated]),
            _ => None,
        });
        let borne = marks.map(|worn| Leafed { marks: worn, held: BTreeSet::from([owner]) });
        let taken = || graph.bearing(member.method, None).filter_map(|slot| slot.written.first());
        inner.filter(|passed| borne.as_ref() == Some(&passed.leaf) || taken().any(|typed| typed == *passed))
    }

    fn finding(graph: &Resolved, member: &Member, given: &Slot) -> Finding {
        let unparsed = Unparsed::Returned(Text::from(graph.item(member.method)));
        given.line.found(&unparsed).in_file(Rule::ParsedValues, &graph.filing(given.file).path)
    }
}
