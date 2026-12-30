use file_ports::Line;

use crate::finding::Found;
use crate::gate::Gate;
use crate::model::{Attribute, Attributes, Token, Visibility};

#[derive(Clone, Copy, Debug)]
pub(crate) struct Head<'node> {
    attributes: Attributes<'node>,
    visibility: Visibility,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Hidden {
    GatedOnTest,
    DocHidden,
}

impl<'node> Head<'node> {
    pub(crate) fn new(attributes: Attributes<'node>, visibility: Visibility) -> Head<'node> {
        Head { attributes, visibility }
    }

    pub(crate) fn of(item: &'node syn::Item) -> Option<Head<'node>> {
        let head = match item {
            syn::Item::Const(constant) => Some((&constant.attrs, &constant.vis)),
            syn::Item::Enum(declared) => Some((&declared.attrs, &declared.vis)),
            syn::Item::Fn(function) => Some((&function.attrs, &function.vis)),
            syn::Item::Mod(module) => Some((&module.attrs, &module.vis)),
            syn::Item::Static(declared) => Some((&declared.attrs, &declared.vis)),
            syn::Item::Struct(declared) => Some((&declared.attrs, &declared.vis)),
            syn::Item::Trait(declared) => Some((&declared.attrs, &declared.vis)),
            syn::Item::Type(declared) => Some((&declared.attrs, &declared.vis)),
            syn::Item::Union(declared) => Some((&declared.attrs, &declared.vis)),
            syn::Item::Use(import) => Some((&import.attrs, &import.vis)),
            _ => None,
        };
        head.map(|(attributes, visibility)| Head::new(attributes.as_slice().into(), Visibility::of(visibility)))
    }

    pub(crate) fn member(member: &'node syn::ImplItem) -> Option<Head<'node>> {
        let head = match member {
            syn::ImplItem::Const(constant) => Some((&constant.attrs, &constant.vis)),
            syn::ImplItem::Fn(function) => Some((&function.attrs, &function.vis)),
            syn::ImplItem::Type(alias) => Some((&alias.attrs, &alias.vis)),
            _ => None,
        };
        head.map(|(attributes, visibility)| Head::new(attributes.as_slice().into(), Visibility::of(visibility)))
    }

    pub(crate) fn hidden(self, enclosing: Option<Hidden>) -> Option<Found> {
        let hidden = Hidden::of(self.attributes).or(enclosing)?;
        match self.visibility {
            Visibility::Public(line) | Visibility::Restricted(line) => Some(hidden.found(line)),
            Visibility::Private => None,
        }
    }
}

impl Hidden {
    pub(crate) fn of(attributes: Attributes<'_>) -> Option<Hidden> {
        let gated = attributes.gate().only(Gate::Skipped).map(|_skipped| Hidden::GatedOnTest);
        gated.or_else(|| attributes.iter().find_map(Hidden::hiding))
    }

    fn hiding(attribute: Attribute<'_>) -> Option<Hidden> {
        attribute.path().single().filter(|name| *name == "doc")?;
        let hidden =
            attribute.listed()?.trees().into_iter().find(|tree| matches!(tree, Token::Word(word) if word == "hidden"));
        hidden.map(|_| Hidden::DocHidden)
    }

    fn found(self, line: Line) -> Found {
        match self {
            Hidden::GatedOnTest => {
                Found::at(line, "visible item gated on test", "remove the gate and test through the real public API")
            }
            Hidden::DocHidden => {
                Found::at(line, "#[doc(hidden)] on a visible item", "document it as real API, or make it private")
            }
        }
    }
}
