use claims::Named;
use syn::{ImplItem, Item, TraitItem};

use crate::model::{Constructor, Leaves};

#[derive(Debug)]
pub(crate) struct Titled(pub Vec<Named>);

impl From<&Item> for Titled {
    fn from(item: &Item) -> Titled {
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
        Titled(ident.map(Named::told).into_iter().chain(heads).collect())
    }
}

impl From<&ImplItem> for Titled {
    fn from(member: &ImplItem) -> Titled {
        let ident = match member {
            ImplItem::Const(named) => Some(&named.ident),
            ImplItem::Fn(named) => Some(&named.sig.ident),
            ImplItem::Type(named) => Some(&named.ident),
            _ => None,
        };
        Titled(ident.into_iter().map(Named::told).collect())
    }
}

impl From<&TraitItem> for Titled {
    fn from(member: &TraitItem) -> Titled {
        let ident = match member {
            TraitItem::Const(named) => Some(&named.ident),
            TraitItem::Fn(named) => Some(&named.sig.ident),
            TraitItem::Type(named) => Some(&named.ident),
            _ => None,
        };
        Titled(ident.into_iter().map(Named::told).collect())
    }
}
