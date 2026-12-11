use std::ops::RangeInclusive;

use file_ports::Location;
use newtype::Wrapping;
use pipeline::Measure;
use proc_macro2::Ident;
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{ImplItem, Item, TraitItem, Type};

use crate::cited::{Named, Placed};
use crate::failure::Failure;
use crate::tokens::Tokens;
use crate::tree::Tree;

#[derive(Debug)]
pub(crate) struct Spans(Vec<RangeInclusive<usize>>);

#[derive(Debug)]
struct Placing<'name> {
    name: &'name Named,
    spans: Vec<RangeInclusive<usize>>,
}

impl Named {
    pub(crate) fn placed(&self, tree: &Tree, real: &Location) -> Result<Spans, Failure> {
        let mut placing = Placing { name: self, spans: Vec::new() };
        let attempt = tree.text(real).map(syn::parse_file).transpose();
        let parsed = attempt.map_err(|source| Failure::Parse {
            path: Location::clone(&tree.shown(real)),
            line: source.span().start().line,
            source,
        })?;
        parsed.map_or_default(|file| placing.visit_file(&file));
        Ok(Spans(placing.spans))
    }
}

impl Placed {
    pub(crate) fn real(&self, tree: &Tree) -> Location {
        tree.root().join(self.inner())
    }
}

impl Spans {
    pub(crate) fn lines(&self) -> &[RangeInclusive<usize>] {
        &self.0
    }
}

impl Placing<'_> {
    fn spanned(&mut self, ident: Option<&Ident>, whole: &impl Spanned) {
        let span = whole.span();
        let matched = ident.filter(|named| *named == self.name.inner().as_str());
        self.spans.joining(Vec::from_iter(matched.map(|_| span.start().line..=span.end().line)));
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
                let ty = Placing::last(&block.self_ty).filter(|ident| *ident == self.name.inner().as_str());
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
