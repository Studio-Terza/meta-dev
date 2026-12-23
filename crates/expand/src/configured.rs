use file_ports::{Files, Location};
use quote::quote;

use crate::expansion::Embedding;
use crate::filed::Filed;
use crate::item::Item;
use crate::marks::Marker;
use crate::refused::Refused;
use crate::written::Written;

#[derive(Debug)]
pub(crate) struct Configured;

impl Embedding for Configured {
    fn embedding(item: Item, files: &impl Files, base: &Location) -> Result<Written, Refused> {
        let toml = Filed::read(&item, Marker::Configured, files, base)?;
        let name = item.name;
        let expansion = quote! {
            impl ::toml_ports::Configured for #name {
                fn configured() -> ::core::result::Result<Self, ::toml_ports::Unread> {
                    ::toml_ports::Toml::read(&::file_ports::Text::from(#toml))
                }
            }
        };
        Ok(expansion.into())
    }
}
