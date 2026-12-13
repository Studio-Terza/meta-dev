use rustc_lexer::{FrontmatterAllowed, TokenKind, strip_shebang, tokenize};

use crate::finding::{Findings, Found};
use crate::hooks::{Descent, Hooks, Node, Nodes};
use crate::lint::{Lint, Telling};
use crate::model::File;
use crate::source::Source;

#[derive(Debug)]
pub(crate) struct NoComments;

#[derive(Debug)]
enum Lexed {
    Scanning { offset: usize, line: usize },
    Unscanned,
}

impl NoComments {
    const FIX: &'static str = "delete it and say the same in the names of the code";
    const UNSCANNED: &'static str = "a token longer than this machine counts, so the rest of the file went unread";
    const UNSCANNED_FIX: &'static str = "split the file into ones this machine can index";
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
        let start = Lexed::Scanning { offset: shebang, line: 1 };
        let tokens = tokenize(text.get(shebang..).unwrap_or_default(), FrontmatterAllowed::Yes);
        let found = tokens
            .scan(start, |lexed, token| match (&*lexed, usize::try_from(token.len)) {
                (Lexed::Scanning { offset, line }, Ok(length)) => {
                    let (at, row) = (*offset, *line);
                    let end = at + length;
                    let crossed = text.get(at..end).map_or(0, |spelled| spelled.matches('\n').count());
                    *lexed = Lexed::Scanning { offset: end, line: row + crossed };
                    let commented =
                        matches!(token.kind, TokenKind::LineComment { .. } | TokenKind::BlockComment { .. });
                    Some(Vec::from_iter(commented.then(|| Found::at(row, "comment", NoComments::FIX))))
                }
                (Lexed::Scanning { line, .. }, Err(_unsized)) => {
                    let unscanned = Found::at(*line, NoComments::UNSCANNED, NoComments::UNSCANNED_FIX);
                    *lexed = Lexed::Unscanned;
                    Some(vec![unscanned])
                }
                (Lexed::Unscanned, _) => None,
            })
            .flatten();
        Findings::found(NoComments::HEADLINE, source.shown(), found.collect::<Vec<Found>>())
    }
}
