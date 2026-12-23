use std::ops::RangeInclusive;

use file_ports::Location;
use invariants::Ignoring;
use newtype_derive::{Deserialize, Newtype, Serialize};
use pipeline::Measure;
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
    fn spanned(&mut self, names: impl IntoIterator<Item = Named>, whole: &impl Spanned) {
        let extents = names.into_iter().map(|named| Extent { named, lines: Line::spanning(whole.span()) });
        self.0.joining(extents.collect());
    }
}

impl<'ast> Visit<'ast> for Spans {
    fn visit_item(&mut self, item: &'ast Item) {
        visit::visit_item(self, item);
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
            _ => None,
        };
        let headed = match item {
            Item::Impl(block) => {
                let worn = block.trait_.as_ref().map(|(_, path, _)| Leaves::from(path));
                [Leaves::from(&*block.self_ty)].into_iter().chain(worn).collect()
            }
            _ => Vec::new(),
        };
        let heads = headed.iter().filter_map(|leaves| match &leaves.written.first()?.made {
            Constructor::Named(spelling) => spelling.last().cloned(),
            Constructor::Builtin(_) => None,
        });
        self.spanned(ident.map(Named::from).into_iter().chain(heads), item);
    }

    fn visit_impl_item(&mut self, member: &'ast ImplItem) {
        let ident = match member {
            ImplItem::Const(named) => Some(&named.ident),
            ImplItem::Fn(named) => Some(&named.sig.ident),
            ImplItem::Type(named) => Some(&named.ident),
            _ => None,
        };
        self.spanned(ident.map(Named::from), member);
        visit::visit_impl_item(self, member);
    }

    fn visit_trait_item(&mut self, member: &'ast TraitItem) {
        let ident = match member {
            TraitItem::Const(named) => Some(&named.ident),
            TraitItem::Fn(named) => Some(&named.sig.ident),
            TraitItem::Type(named) => Some(&named.ident),
            _ => None,
        };
        self.spanned(ident.map(Named::from), member);
        visit::visit_trait_item(self, member);
    }
}
