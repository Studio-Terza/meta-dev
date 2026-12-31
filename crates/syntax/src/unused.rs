use std::iter;

use pipeline::Measure;
use proc_macro2::{Spacing, TokenStream, TokenTree};
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{
    Ident, ImplItem, ImplItemConst, ImplItemFn, Item, ItemConst, ItemEnum, ItemFn, ItemImpl, ItemStruct, ItemTrait,
    ItemType, ItemUse, Macro, Signature, TraitItem, TraitItemConst, TraitItemFn, TraitItemType, Visibility,
};

use crate::braces::Braces;
use crate::file::{File, Place};
use crate::lint::Found;
use crate::metadata::Metadata;
use crate::typed::Typed;
use crate::uses::{Extent, Spot, Uses};

#[derive(Debug)]
pub(crate) struct Unused<'run> {
    file: &'run File<'run>,
    declared: Vec<Named>,
    blocks: Vec<Named>,
    exports: Vec<Extent>,
    written: Vec<Named>,
}

#[derive(Debug)]
struct Named {
    name: Ident,
    at: Spot,
    whole: Extent,
}

impl<'run> Unused<'run> {
    pub(crate) const HEADLINE: &'static str =
        "the source of some crate uses every public item; delete it, or move what only tests use to a crate of tests";
    const WRITERS: [&'static str; 2] = ["macro_rules", "quote"];

    pub(crate) fn all(metadata: &Metadata, files: &'run [File<'run>], uses: &Uses) -> Vec<Found> {
        let read: Vec<Unused<'run>> = files.iter().map(Unused::read).collect();
        let (shipped, tests): (Vec<_>, Vec<_>) = read.iter().partition(|each| each.file.place() == Place::Shipped);
        let blocks: Vec<&Named> = shipped.iter().flat_map(|each| &each.blocks).collect();
        let written: Vec<&Named> = shipped.iter().flat_map(|each| &each.written).collect();
        let exports: Vec<&Extent> = shipped.iter().flat_map(|each| &each.exports).collect();
        let tested: Vec<Extent> = tests.iter().map(|each| each.file.whole()).collect();
        let declared = shipped.iter().flat_map(|each| each.declared.iter().map(|item| (each.file, item)));
        let unused = declared.filter(|(file, item)| {
            let own = blocks.iter().filter(|block| uses.at(&item.at, &block.at).is_some()).chain([item]);
            let spared = tested.iter().filter(|_| file.users(metadata) == Place::Shipped);
            let apart = own.map(|named| &named.whole).chain(exports.iter().copied()).chain(spared);
            uses.beyond(&item.at, &apart.collect::<Vec<&Extent>>()).is_none()
                && !written.iter().any(|name| name.writes(item).is_some())
        });
        unused.map(|(file, item)| file.found(&item.name, &item.name)).collect()
    }

    fn read(file: &'run File<'run>) -> Unused<'run> {
        let mut read = Unused { file, declared: vec![], blocks: vec![], exports: vec![], written: vec![] };
        file.walk(&mut read);
        read
    }
}

impl Named {
    fn new(file: &File<'_>, name: &Ident, whole: &impl Spanned) -> Named {
        Named { name: name.clone(), at: file.spot(name), whole: file.extent(whole) }
    }

    fn open(file: &File<'_>, seen: &Visibility, name: &Ident, whole: &impl Spanned) -> Vec<Named> {
        let open = matches!(seen, Visibility::Public(_)).then(|| Named::new(file, name, whole));
        open.into_iter().collect()
    }

    fn written(file: &File<'_>, tokens: &TokenStream) -> Vec<Named> {
        let trees: Vec<TokenTree> = tokens.clone().into_iter().collect();
        let marks = trees.iter().map(|tree| match tree {
            TokenTree::Punct(mark) => Some((mark.as_char(), mark.spacing())),
            TokenTree::Ident(_) | TokenTree::Group(_) | TokenTree::Literal(_) => None,
        });
        let before = iter::once(None).chain(marks.clone());
        let earlier = [None, None].into_iter().chain(marks);
        let names = trees.iter().zip(before.zip(earlier)).flat_map(|each| match each {
            (TokenTree::Ident(name), (Some((':', _)), Some((':', Spacing::Joint))) | (Some(('.', _)), _)) => {
                vec![Named::new(file, name, name)]
            }
            (TokenTree::Group(group), _) => Named::written(file, &group.stream()),
            _ => Vec::new(),
        });
        names.collect()
    }

    fn writes(&self, item: &Named) -> Option<&Named> {
        (self.name == item.name && item.whole.holds(&self.at).is_none()).then_some(self)
    }
}

impl<'ast> Visit<'ast> for Unused<'_> {
    fn visit_item(&mut self, item: &'ast Item) {
        let declared = match item {
            Item::Const(ItemConst { vis, ident, .. })
            | Item::Enum(ItemEnum { vis, ident, .. })
            | Item::Fn(ItemFn { vis, sig: Signature { ident, .. }, .. })
            | Item::Struct(ItemStruct { vis, ident, .. })
            | Item::Trait(ItemTrait { vis, ident, .. })
            | Item::Type(ItemType { vis, ident, .. }) => Named::open(self.file, vis, ident, item),
            Item::Macro(held) => {
                let exported = held.attrs.iter().any(|attribute| attribute.path().is_ident("macro_export"));
                held.ident.iter().filter(|_| exported).map(|name| Named::new(self.file, name, item)).collect()
            }
            _ => Vec::new(),
        };
        self.declared.joining(declared);
        visit::visit_item(self, item);
    }

    fn visit_impl_item(&mut self, item: &'ast ImplItem) {
        let declared = match item {
            ImplItem::Const(ImplItemConst { vis, ident, .. })
            | ImplItem::Fn(ImplItemFn { vis, sig: Signature { ident, .. }, .. }) => {
                Named::open(self.file, vis, ident, item)
            }
            _ => Vec::new(),
        };
        self.declared.joining(declared);
        visit::visit_impl_item(self, item);
    }

    fn visit_item_trait(&mut self, held: &'ast ItemTrait) {
        let declared = held.items.iter().flat_map(|item| match item {
            TraitItem::Const(TraitItemConst { ident, .. })
            | TraitItem::Fn(TraitItemFn { sig: Signature { ident, .. }, .. })
            | TraitItem::Type(TraitItemType { ident, .. }) => Named::open(self.file, &held.vis, ident, item),
            _ => Vec::new(),
        });
        let named = declared.collect();
        self.declared.joining(named);
        visit::visit_item_trait(self, held);
    }

    fn visit_item_impl(&mut self, block: &'ast ItemImpl) {
        let named = Typed::last(&block.self_ty).map(|last| Named::new(self.file, &last.ident, block));
        self.blocks.joining(named.into_iter().collect());
        visit::visit_item_impl(self, block);
    }

    fn visit_item_use(&mut self, import: &'ast ItemUse) {
        let export = matches!(import.vis, Visibility::Public(_)).then(|| self.file.extent(import));
        self.exports.joining(export.into_iter().collect());
    }

    fn visit_macro(&mut self, invocation: &'ast Macro) {
        let writes = Unused::WRITERS.iter().any(|writer| invocation.path.is_ident(writer));
        self.written.joining(if writes { Named::written(self.file, &invocation.tokens) } else { Vec::new() });
        Braces::walk(invocation, self);
    }
}
