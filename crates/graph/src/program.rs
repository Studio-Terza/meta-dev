use std::ops::RangeInclusive;
use std::sync::Arc;

use file_ports::Location;
use pipeline::{Gathered, Measure};
use thread_ports::{Spread, Threads};

use crate::claims::Claim;
use crate::heard::{Extent, Filing, Heard, Utterance};
use crate::line::Line;
use crate::named::Named;
use crate::resolved::Resolved;
use crate::resolving::Resolving;
use crate::spent::{Spent, Stage};

#[derive(Debug)]
pub struct Speech {
    pub filing: Arc<Filing>,
    pub claims: Vec<Claim>,
    pub said: Gathered<Utterance>,
    pub extents: Gathered<Extent>,
}

#[derive(Debug)]
pub struct Program {
    pub graph: Resolved,
    pub bodies: Vec<Speech>,
    pub unreached: Vec<Arc<Location>>,
}

impl Program {
    pub fn of(files: Vec<Heard>, unreached: Vec<Arc<Location>>, spent: &mut Spent) -> Program {
        let resolving = spent.timed(Stage::Read, || Resolving::of(&files));
        let mut speaking = Spent::default();
        let read = || Resolved::of(&files, &resolving, spent);
        let spoken = || {
            speaking.timed(Stage::Speak, || {
                let within = resolving.within(&files);
                files.as_slice().spread(|heard| within.stated(heard, &heard.spoken))
            })
        };
        let (graph, every) = Threads::both(read, spoken, |graph, every| (graph, every));
        spent.joining(speaking);
        let bodies = files.into_iter().zip(every).map(|(heard, claims)| Speech {
            filing: heard.filing,
            claims: claims.into_iter().filter(|claim| claim.relation.anchor().is_some()).collect(),
            said: heard.said,
            extents: heard.extents,
        });
        Program { graph, bodies: bodies.collect(), unreached }
    }

    #[must_use]
    pub fn placed(&self, path: &Location, named: &Named) -> Vec<RangeInclusive<Line>> {
        let filed = self.bodies.iter().filter(|speech| *speech.filing.path == *path);
        let extents = filed.flat_map(|speech| speech.extents.iter()).filter(|extent| extent.named == *named);
        extents.map(|extent| extent.lines.clone()).collect()
    }
}
