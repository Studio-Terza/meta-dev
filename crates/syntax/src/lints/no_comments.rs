use invariants::Ignoring;
use rustc_lexer::{FrontmatterAllowed, TokenKind, strip_shebang, tokenize};

use crate::finding::{Findings, Found};
use crate::hooks::{Descent, Hooks, Node, Nodes};
use crate::ignored::Ignored;
use crate::lint::{Lint, Telling};
use crate::model::File;
use crate::source::Source;

#[derive(Debug)]
pub(crate) struct NoComments;

#[derive(Debug)]
struct Lexed {
    offset: usize,
    line: usize,
}

impl NoComments {
    const FIX: &'static str = "delete it and say the same in the names of the code";
}

impl Hooks for NoComments {
    const READS: Nodes = Nodes::of(&[Node::File]);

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
        let text = source.text();
        let shebang = strip_shebang(text).unwrap_or(0);
        let start = Lexed { offset: shebang, line: 1 };
        let tokens = tokenize(text.get(shebang..).unwrap_or_default(), FrontmatterAllowed::Yes);
        let found = tokens
            .scan(start, |lexed, token| {
                let line = lexed.line;
                let end = lexed.offset + usize::try_from(token.len).ignoring(Ignored::BeyondRange)?;
                let crossed = text.get(lexed.offset..end).map_or(0, |spelled| spelled.matches('\n').count());
                *lexed = Lexed { offset: end, line: line + crossed };
                Some(
                    matches!(token.kind, TokenKind::LineComment { .. } | TokenKind::BlockComment { .. })
                        .then_some(line),
                )
            })
            .flatten()
            .map(|line| Found::at(line, "comment", NoComments::FIX));
        Findings::found(NoComments::HEADLINE, source.shown(), found.collect::<Vec<Found>>())
    }
}
