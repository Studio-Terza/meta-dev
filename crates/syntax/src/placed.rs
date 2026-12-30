use std::ops::RangeInclusive;

use file_ports::{Line, Location};
use pipeline::Measure;
use proc_macro2::Ident;
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{ImplItem, Item, TraitItem, Type};

use crate::cited::Named;
use crate::tokens::Tokens;
use crate::tree::Tree;

#[derive(Debug)]
pub(crate) struct Spans(Vec<RangeInclusive<Line>>);

#[derive(Debug)]
struct Placing<'name> {
    name: &'name Named,
    spans: Vec<RangeInclusive<Line>>,
}

pub(crate) trait Lined: Spanned {
    fn line(&self) -> Line {
        Line::from(self.span().start().line)
    }

    fn last_line(&self) -> Line {
        Line::from(self.span().end().line)
    }
}

impl<Whole: Spanned> Lined for Whole {}

impl Named {
    pub(crate) fn placed(&self, tree: &Tree, real: &Location) -> Spans {
        let mut placing = Placing { name: self, spans: Vec::new() };
        tree.parsed(real).map_or_default(|file| placing.visit_file(&file));
        Spans(placing.spans)
    }
}

impl Spans {
    pub(crate) fn any(&self) -> Option<&Spans> {
        self.0.first().map(|_span| self)
    }

    pub(crate) fn over(&self, line: Line) -> Option<&Spans> {
        self.0.iter().find(|span| span.contains(&line)).map(|_span| self)
    }
}

impl Placing<'_> {
    fn spanned(&mut self, ident: Option<&Ident>, whole: &impl Spanned) {
        let matched = ident.filter(|named| *self.name == **named);
        self.spans.joining(Vec::from_iter(matched.map(|_| whole.line()..=whole.last_line())));
    }

    fn last(written: &Type) -> Option<&Ident> {
        match Tokens::bare(written) {
            Type::Path(path) => path.path.segments.last().map(|segment| &segment.ident),
            _ => None,
        }
    }
}

impl<'ast> Visit<'ast> for Placing<'_> {
    fn visit_item(&mut self, item: &'ast Item) {
        let ident = match item {
            Item::Const(named) => Some(&named.ident),
            Item::Enum(named) => Some(&named.ident),
            Item::Fn(named) => Some(&named.sig.ident),
            Item::Macro(named) => named.ident.as_ref(),
            Item::Mod(named) => Some(&named.ident),
            Item::Static(named) => Some(&named.ident),
            Item::Struct(named) => Some(&named.ident),
            Item::Trait(named) => Some(&named.ident),
            Item::Type(named) => Some(&named.ident),
            Item::Union(named) => Some(&named.ident),
            Item::Impl(block) => {
                let traited = block.trait_.as_ref().and_then(|(_, path, _)| path.segments.last());
                let ty = Placing::last(&block.self_ty).filter(|ident| *self.name == **ident);
                ty.or(traited.map(|segment| &segment.ident))
            }
            _ => None,
        };
        self.spanned(ident, item);
        visit::visit_item(self, item);
    }

    fn visit_impl_item(&mut self, member: &'ast ImplItem) {
        let ident = match member {
            ImplItem::Const(named) => Some(&named.ident),
            ImplItem::Fn(named) => Some(&named.sig.ident),
            ImplItem::Type(named) => Some(&named.ident),
            _ => None,
        };
        self.spanned(ident, member);
        visit::visit_impl_item(self, member);
    }

    fn visit_trait_item(&mut self, member: &'ast TraitItem) {
        let ident = match member {
            TraitItem::Const(named) => Some(&named.ident),
            TraitItem::Fn(named) => Some(&named.sig.ident),
            TraitItem::Type(named) => Some(&named.ident),
            _ => None,
        };
        self.spanned(ident, member);
        visit::visit_trait_item(self, member);
    }
}
