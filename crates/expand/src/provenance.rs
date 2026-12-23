use quote::quote;

use crate::expansion::Expansion;
use crate::item::{Branch, Item, Shape};
use crate::refused::Refused;
use crate::written::Written;

#[derive(Debug)]
pub(crate) struct Ours;

#[derive(Debug)]
pub(crate) struct Foreign;

impl Expansion for Ours {
    fn expansion(item: Item) -> Result<Written, Refused> {
        let Item { own, generic, shape, .. } = item;
        let origin = quote!(::json_ports::Ours);
        let fields = match shape {
            Shape::Struct(fields) | Shape::Union(fields) => vec![fields],
            Shape::Enum(branches) => branches.into_iter().map(|Branch { fields, .. }| fields).collect(),
        };
        let types = fields.iter().flat_map(AsRef::as_ref).map(|field| &field.held);
        let bounds = types.map(|held| quote!(#held: ::json_ports::Provenance<Origin = #origin>).into());
        Ok(generic
            .bounded(bounds)
            .implemented(&quote!(::json_ports::Provenance for #own), &quote!(type Origin = #origin;)))
    }
}

impl Expansion for Foreign {
    fn expansion(item: Item) -> Result<Written, Refused> {
        let Item { own, generic, .. } = item;
        let origin = quote!(::json_ports::Foreign);
        Ok(generic.implemented(&quote!(::json_ports::Provenance for #own), &quote!(type Origin = #origin;)))
    }
}
