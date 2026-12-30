use crate::finding::Findings;
use crate::hooks::{Descent, Hooks, Node};
use crate::lint::{Lint, Telling};
use crate::model::File;
use crate::source::Source;

#[derive(Debug)]
pub(crate) struct NoComments;

impl NoComments {
    const FIX: &'static str = "delete it and say the same in the names of the code";
}

impl Hooks for NoComments {
    const READS: &'static [Node] = &[Node::File];

    fn file(&mut self, _: File<'_>) -> Descent {
        Descent::Over
    }
}

impl<'file> Lint<'file> for NoComments {
    const HEADLINE: &'static str = "comments are not allowed in this repository";

    fn new(_: &'file Source) -> NoComments {
        NoComments
    }
}

impl<'file> Telling<'file> for NoComments {
    type Fact = Findings;

    fn fact(self, source: &'file Source) -> Findings {
        source.findings(NoComments::HEADLINE, source.lexed().filter_map(|token| token.comment(NoComments::FIX)))
    }
}
