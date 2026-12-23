use std::ops::RangeInclusive;

use file_ports::Location;
use invariants::Ignoring;
use newtype_derive::{Deserialize, Newtype, Serialize};
use pipeline::Measure;
use proc_macro2::Ident;
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{ImplItem, Item, TraitItem};

use crate::cited::Named as Cited;
use crate::finding::Line;
use crate::ignored::Ignored;
use crate::model::{Constructor, Leaves};
use crate::named::Named;
use crate::parsed::Parsed;
use crate::tree::{Spotted, Tree};

#[derive(Debug)]
struct Extent {
    named: Named,
    lines: RangeInclusive<Line>,
}

#[derive(Debug, Default)]
struct Spans(Vec<Extent>);

#[derive(Newtype, Deserialize, Serialize, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Placed(Location);

impl Placed {
    pub(crate) fn spotted(&self, tree: &Tree) -> Spotted {
        tree.spotted(&self.0)
    }
}

impl Cited {
    pub(crate) fn placed(&self, tree: &Tree, real: &Location) -> Vec<RangeInclusive<Line>> {
        let parsed = tree.text(real).and_then(|text| text.as_ref().parse::<Parsed>().ignoring(Ignored::Unparsed));
        let mut spans = Spans::default();
        parsed.map_or_default(|file| file.walk(&mut spans));
        let named = Named::from(self.to_string().as_str());
        spans.0.into_iter().filter(|extent| extent.named == named).map(|extent| extent.lines).collect()
    }
}

impl Spans {
    fn spanned(&mut self, idents: &[Option<&Ident>], whole: &impl Spanned) {
        let named = idents.iter().flatten();
        let extents = named.map(|ident| Extent { named: Named::from(*ident), lines: Line::spanning(whole.span()) });
        self.0.joining(extents.collect());
    }

    fn implemented(&mut self, headed: impl IntoIterator<Item = Leaves>, whole: &impl Spanned) {
        let extents = headed.into_iter().filter_map(|leaves| match &leaves.written.first()?.made {
            Constructor::Named(spelling) => {
                Some(Extent { named: spelling.last()?.clone(), lines: Line::spanning(whole.span()) })
            }
            Constructor::Builtin(_) => None,
        });
        self.0.joining(extents.collect());
    }
}

impl<'ast> Visit<'ast> for Spans {
    fn visit_item(&mut self, item: &'ast Item) {
        visit::visit_item(self, item);
        match item {
            Item::Const(named) => self.spanned(&[Some(&named.ident)], item),
            Item::Enum(named) => self.spanned(&[Some(&named.ident)], item),
            Item::Fn(named) => self.spanned(&[Some(&named.sig.ident)], item),
            Item::Macro(named) => self.spanned(&[named.ident.as_ref()], item),
            Item::Mod(named) => self.spanned(&[Some(&named.ident)], item),
            Item::Static(named) => self.spanned(&[Some(&named.ident)], item),
            Item::Struct(named) => self.spanned(&[Some(&named.ident)], item),
            Item::Trait(named) => self.spanned(&[Some(&named.ident)], item),
            Item::Type(named) => self.spanned(&[Some(&named.ident)], item),
            Item::Union(named) => self.spanned(&[Some(&named.ident)], item),
            Item::Impl(block) => {
                let worn = block.trait_.as_ref().map(|(_, path, _)| Leaves::from(path));
                self.implemented([Leaves::from(&*block.self_ty)].into_iter().chain(worn), item);
            }
            _ => {}
        }
    }

    fn visit_impl_item(&mut self, member: &'ast ImplItem) {
        let ident = match member {
            ImplItem::Const(named) => Some(&named.ident),
            ImplItem::Fn(named) => Some(&named.sig.ident),
            ImplItem::Type(named) => Some(&named.ident),
            _ => None,
        };
        self.spanned(&[ident], member);
        visit::visit_impl_item(self, member);
    }

    fn visit_trait_item(&mut self, member: &'ast TraitItem) {
        let ident = match member {
            TraitItem::Const(named) => Some(&named.ident),
            TraitItem::Fn(named) => Some(&named.sig.ident),
            TraitItem::Type(named) => Some(&named.ident),
            _ => None,
        };
        self.spanned(&[ident], member);
        visit::visit_trait_item(self, member);
    }
}
