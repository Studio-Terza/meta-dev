use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use file_ports::{Joint, Location, Text};
use number_ports::Count;
use pipeline::Measure;

use crate::finding::{Finding, Line};
use crate::program::Program;
use crate::resolved::{Id, Member, Resolved, Shaped};
use crate::rule::Rule;
use crate::workspace::Package;

#[derive(Debug)]
pub(crate) struct OneEdge;

#[derive(strum::Display, strum::EnumMessage, Clone, Debug)]
enum Doubled {
    #[strum(
        to_string = "{held} has {count} edges of one shape: {sites}",
        message = "keep one method per shape: merge them, or name what differs in a type or a trait"
    )]
    Edges { held: Text, count: Count, sites: Text },
}

#[derive(strum::Display, Clone, Debug)]
enum Site<'graph> {
    #[strum(to_string = "inherent {method} at {path}:{line}")]
    Inherent { method: Text, path: &'graph Location, line: Line },
    #[strum(to_string = "{worn} {method} at {path}:{line}")]
    Worn { worn: Text, method: Text, path: &'graph Location, line: Line },
}

impl OneEdge {
    pub(crate) fn judged(program: &Program, _: &[Arc<Package>]) -> Vec<Finding> {
        let graph = &program.graph;
        let grouped = graph.owners().flat_map(|owned| {
            let members = owned.members.iter();
            members.map(move |member| BTreeMap::from([((owned.owner, graph.shaped(member.method)), vec![*member])]))
        });
        let shaped: BTreeMap<(Id, Shaped<Id>), Vec<Member>> = Measure::total(grouped);
        let crowded = shaped.into_iter().filter(|(_shape, members)| members.len() > 1);
        let doubled = crowded.filter(|(_shape, members)| {
            let worn = members.iter().filter_map(|member| graph.colour(member.method));
            let colours: BTreeSet<Vec<Id>> = worn.collect();
            colours.len() < members.len()
        });
        doubled.filter_map(|((owner, _shape), members)| OneEdge::finding(graph, owner, members)).collect()
    }

    fn finding(graph: &Resolved, owner: Id, members: Vec<Member>) -> Option<Finding> {
        let mut ordered = members;
        ordered.sort_by_key(|member| {
            (graph.worn(member.method), graph.item(member.method), &graph.filing(member.file).path, member.line)
        });
        let sites = ordered.iter().map(|member| {
            let method = Text::from(graph.item(member.method));
            let path = &graph.filing(member.file).path;
            match graph.worn(member.method).map(Text::from) {
                Some(worn) => Site::Worn { worn, method, path, line: member.line },
                None => Site::Inherent { method, path, line: member.line },
            }
        });
        ordered.first().map(|first| {
            let doubled = Doubled::Edges {
                held: Text::from(graph.item(owner)),
                count: Count::of(&ordered),
                sites: Joint::Listed.joining(sites),
            };
            first.line.found(&doubled).in_file(Rule::OneEdge, &graph.filing(first.file).path)
        })
    }
}
