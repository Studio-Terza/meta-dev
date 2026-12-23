use pipeline::Measure;
use rayon::join;

use crate::bodies::Spoken;
use crate::claims::{Claimed, Filed};
use crate::resolved::Resolved;
use crate::resolving::Resolving;
use crate::spent::{Spent, Stage};

#[derive(Debug)]
pub(crate) struct Program {
    pub graph: Resolved,
    pub bodies: Spoken,
}

impl Program {
    pub(crate) fn of(claimed: &Claimed, bodies: &Claimed, spent: &mut Spent) -> Program {
        let files: Vec<Filed<'_>> = claimed.files().collect();
        let resolving = spent.timed(Stage::Read, || Resolving::of(&files));
        let mut speaking = Spent::default();
        let (graph, spoken) = join(
            || Resolved::of(&files, &resolving, spent),
            || speaking.timed(Stage::Speak, || Spoken::of(bodies, &resolving)),
        );
        spent.joining(speaking);
        Program { graph, bodies: spoken }
    }
}
