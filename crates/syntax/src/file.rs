use std::fmt;

use file_ports::{Line, Location, Text};
use invariants::Ignoring;
use json_ports::Grammar;
use pipeline::Count;
use rustc_lexer::{FrontmatterAllowed, TokenKind, tokenize};
use syn::spanned::Spanned;
use syn::visit::Visit;

use crate::braces::Braces;
use crate::failure::Failure;
use crate::ignored::Ignored;
use crate::lint::Found;
use crate::metadata::{Charter, Metadata, Package};
use crate::uses::{Extent, Spot};

#[derive(Debug)]
pub struct File<'run> {
    package: &'run Package,
    within: Location,
    shown: Location,
    text: String,
    syntax: syn::File,
    braces: Braces,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Place {
    Shipped,
    Tests,
}

impl<'run> File<'run> {
    pub(crate) fn read(
        package: &'run Package,
        within: Location,
        shown: Location,
        held: &Text,
    ) -> Result<File<'run>, Failure> {
        let text = held.to_string();
        let syntax = syn::parse_file(&text).map_err(|refused| Failure::Parse {
            path: shown.clone(),
            line: Line::from(refused.span().start().line),
            source: refused,
        })?;
        let braces = Braces::within(&syntax);
        Ok(File { package, within, shown, text, syntax, braces })
    }

    pub(crate) fn walk(&self, lint: &mut impl for<'node> Visit<'node>) {
        lint.visit_file(&self.syntax);
        self.braces.walk(lint);
    }

    pub(crate) fn found(&self, node: &impl Spanned, said: impl fmt::Display) -> Found {
        Found::at(&self.shown, Line::from(node.span().start().line), said)
    }

    pub(crate) fn charter(&self) -> Charter {
        self.package.charter()
    }

    pub(crate) fn users(&self, metadata: &Metadata) -> Place {
        metadata.users(self.package)
    }

    pub(crate) fn spot(&self, node: &impl Spanned) -> Spot {
        Spot::new(&self.shown, node.span().start())
    }

    pub(crate) fn whole(&self) -> Extent {
        self.extent(&self.syntax)
    }

    pub(crate) fn extent(&self, node: &impl Spanned) -> Extent {
        let [from, to] = [node.span().start(), node.span().end()].map(|at| Spot::new(&self.shown, at));
        Extent::new(from, to)
    }

    pub(crate) fn place(&self) -> Place {
        let shipped = [Location::from("src"), self.within.clone()];
        if self.within.top().is_some_and(|top| shipped.contains(&top)) { Place::Shipped } else { Place::Tests }
    }

    pub fn parsed<Held: Grammar>(&self) -> Result<Held, Held::Err> {
        self.text.parse()
    }

    pub(crate) fn lines(&self) -> Count {
        Count::of(self.text.matches('\n'))
    }

    pub(crate) fn comments(&self) -> Vec<Found> {
        let tokens = tokenize(&self.text, FrontmatterAllowed::Yes).scan(0, |end, token| {
            let start = *end;
            *end += usize::try_from(token.len).ignoring(Ignored::BeyondRange)?;
            Some((start, token.kind))
        });
        let comments =
            tokens.filter(|(_, kind)| matches!(kind, TokenKind::LineComment { .. } | TokenKind::BlockComment { .. }));
        let starts = comments.filter_map(|(start, _)| self.text.get(..start));
        starts.map(|before| Found::at(&self.shown, Line::after(before), "a comment")).collect()
    }
}
