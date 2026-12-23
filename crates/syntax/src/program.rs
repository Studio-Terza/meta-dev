use std::sync::Arc;

use pipeline::{Gathered, Measure};
use rayon::join;
use rayon::prelude::*;

use crate::claims::Claim;
use crate::heard::{Filing, Heard, Utterance};
use crate::resolved::Resolved;
use crate::resolving::Resolving;
use crate::spent::{Spent, Stage};

#[derive(Debug)]
pub(crate) struct Speech {
    pub filing: Arc<Filing>,
    pub claims: Vec<Claim>,
    pub said: Gathered<Utterance>,
}

#[derive(Debug)]
pub(crate) struct Program {
    pub graph: Resolved,
    pub bodies: Vec<Speech>,
}

impl Program {
    pub(crate) fn of(files: Vec<Heard>, spent: &mut Spent) -> Program {
        let resolving = spent.timed(Stage::Read, || Resolving::of(&files));
        let mut speaking = Spent::default();
        let (graph, spoken) = join(
            || Resolved::of(&files, &resolving, spent),
            || {
                speaking.timed(Stage::Speak, || {
                    let within = resolving.within(&files);
                    let claims = files.par_iter().map(|heard| within.stated(&heard.filing, &heard.spoken));
                    claims.collect::<Vec<Vec<Claim>>>()
                })
            },
        );
        spent.joining(speaking);
        let bodies = files.into_iter().zip(spoken).map(|(heard, claims)| Speech {
            filing: heard.filing,
            claims: claims.into_iter().filter(|claim| claim.relation.anchor().is_some()).collect(),
            said: heard.said,
        });
        Program { graph, bodies: bodies.collect() }
    }
}
