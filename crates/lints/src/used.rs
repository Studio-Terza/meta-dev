use std::sync::Arc;

use claims::{Along, Anchor, Filing, Grain, Item, Kin, Kind, Line, Mark, Named, Relation};
use file_ports::{Location, Text};
use graph::Program;
use workspace::{Claim, Claimed};

#[derive(Clone, Copy, Debug)]
pub(crate) struct Use<'held> {
    pub subject: &'held Item,
    pub reached: &'held Item,
    pub filing: &'held Filing,
    pub line: Line,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Spot<'held> {
    pub path: &'held Arc<Location>,
    pub line: Line,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Crossing {
    pub from: Vec<Named>,
    pub to: Vec<Named>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Overlap {
    Shared,
    Apart,
}

impl<'held> Use<'held> {
    pub(crate) fn every(program: &'held Program) -> impl Iterator<Item = Use<'held>> {
        let graph = &program.graph;
        let stated = graph.stated(Relation::Names(Anchor::Known)).chain(graph.stated(Relation::Binds(Anchor::Known)));
        let signed = stated.map(|row| Use {
            subject: graph.item(row.subject),
            reached: graph.item(row.object),
            filing: graph.filing(row.file),
            line: row.line,
        });
        let spoken = program.bodies.iter().flat_map(|speech| {
            let filing = &*speech.filing;
            speech.claims.iter().map(move |claim| Use {
                subject: &claim.subject,
                reached: &claim.object,
                filing,
                line: claim.line,
            })
        });
        signed.chain(spoken)
    }

    pub(crate) fn spot(self) -> Spot<'held> {
        Spot { path: &self.filing.path, line: self.line }
    }

    pub(crate) fn crossing(self) -> Option<Crossing> {
        let within = self.subject.kind() == Kind::Module && self.subject.kin(self.reached) == Kin::Own;
        let rooted = within && self.subject.steps().first() == self.reached.steps().first();
        let crossing =
            rooted.then(|| Crossing { from: self.subject.spelled(Grain::Rooted), to: self.reached.inside() })?;
        Some(crossing).filter(|edge| edge.from != edge.to)
    }

    pub(crate) fn meeting(self, claim: &Claim) -> Overlap {
        let Use { subject, reached, .. } = self;
        let along = || match reached.along(&claim.path) {
            Along::Above if subject.mark() == Some(Mark::UsedWhole) => Overlap::Shared,
            Along::Within => Overlap::Shared,
            Along::Above | Along::Apart => Overlap::Apart,
        };
        match (claim.claimed, reached.kind(), claim.path.as_slice()) {
            (Claimed::Programs, Kind::Program, _) | (Claimed::Protocols, Kind::Protocol, _) => {
                if Text::from(reached) == claim.name { Overlap::Shared } else { Overlap::Apart }
            }
            (Claimed::Crates, _, _) | (Claimed::Protocols, _, [_, _, ..]) => along(),
            (Claimed::Programs, _, _) | (Claimed::Protocols, _, [] | [_]) => Overlap::Apart,
        }
    }
}

impl Overlap {
    pub(crate) fn of(own: &Claim, other: &Claim) -> Overlap {
        let kinds = own.claimed == other.claimed;
        let [mine, theirs] = [own, other].map(|claim| &claim.path);
        let shorter = mine.len().min(theirs.len());
        let shared = kinds && mine.get(..shorter) == theirs.get(..shorter);
        if shared { Overlap::Shared } else { Overlap::Apart }
    }
}
