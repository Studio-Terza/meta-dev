use std::collections::BTreeSet;
use std::sync::Arc;

use crate::afforded::{Afforded, Member};
use crate::finding::{Finding, Found};
use crate::resolved::Id;
use crate::workspace::Package;

#[derive(Debug)]
pub(crate) struct NoSpills;

impl NoSpills {
    pub(crate) const HEADLINE: &'static str =
        "no type spills its fields: no affordance of a type returns the type one of its fields holds";

    const FIX: &'static str = "move the caller's work into the type, so the field never leaves it";

    pub(crate) fn judged(afforded: &Afforded<'_>, _: &[Arc<Package>]) -> Vec<Finding> {
        let owners = afforded.owners();
        let spilled = owners.flat_map(|owned| {
            let held: Vec<&BTreeSet<Id>> = afforded.held(owned.owner).collect();
            let members = owned.members.iter();
            let given = members.filter_map(|member| Some((afforded.given(member.method)?, member)));
            let spilling = given.filter(|(written, _member)| held.contains(&written));
            let found = spilling.filter_map(|(_written, member)| {
                Some(NoSpills::finding(afforded, afforded.giving(member.method)?, member))
            });
            found.collect::<Vec<Finding>>()
        });
        spilled.collect()
    }

    fn finding(afforded: &Afforded<'_>, head: Id, member: &Member) -> Finding {
        let resolved = afforded.resolved();
        let problem = format_args!(
            "{} hands out {}, the type a field of its owner holds",
            resolved.item(member.method).shown(),
            resolved.item(head).shown()
        );
        Found::at(member.line, problem, NoSpills::FIX).in_file(NoSpills::HEADLINE, &member.path)
    }
}
