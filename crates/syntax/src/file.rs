use std::fmt;

use file_ports::{Line, Location, Part, Text};
use invariants::Ignoring;
use pipeline::Count;
use rustc_lexer::{FrontmatterAllowed, TokenKind, tokenize};
use syn::spanned::Spanned;
use syn::visit::Visit;

use crate::failure::Failure;
use crate::ignored::Ignored;
use crate::lint::Found;
use crate::metadata::{Charter, Metadata, Package};

#[derive(Debug)]
pub(crate) struct File<'run> {
    package: &'run Package,
    within: Location,
    shown: Location,
    text: String,
    syntax: syn::File,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Place {
    Shipped,
    Tests,
}

impl<'run> File<'run> {
    pub(crate) fn read(metadata: &'run Metadata, path: &Location, text: &Text) -> Result<File<'run>, Failure> {
        let shown = metadata.shown(path);
        let package = metadata.holding(path).ok_or_else(|| Failure::Homeless(shown.clone()))?;
        let within = package.within(path).unwrap_or_default();
        let text = text.to_string();
        let syntax = syn::parse_file(&text).map_err(|refused| Failure::Parse {
            path: shown.clone(),
            line: Line::from(refused.span().start().line),
            source: refused,
        })?;
        Ok(File { package, within, shown, text, syntax })
    }

    pub(crate) fn walk(&self, lint: &mut impl for<'node> Visit<'node>) {
        lint.visit_file(&self.syntax);
    }

    pub(crate) fn found(&self, node: &impl Spanned, said: impl fmt::Display) -> Found {
        Found::at(&self.shown, Line::from(node.span().start().line), said)
    }

    pub(crate) fn charter(&self) -> Charter {
        self.package.charter()
    }

    pub(crate) fn place(&self) -> Place {
        let parts: Vec<Part<'_>> = self.within.components().collect();
        match parts.as_slice() {
            [Part::Named(top), _, ..] if *top != "src" => Place::Tests,
            _ => Place::Shipped,
        }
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
        let comments = tokens.filter(|(_, kind)| {
            matches!(kind, TokenKind::LineComment { .. } | TokenKind::BlockComment { .. })
        });
        let starts = comments.filter_map(|(start, _)| self.text.get(..start));
        starts.map(|before| Found::at(&self.shown, Line::after(before), "a comment")).collect()
    }
}
