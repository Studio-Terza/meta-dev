use file_ports::{Files, Location};
use quote::quote;

use crate::expansion::Embedding;
use crate::filed::Filed;
use crate::item::Item;
use crate::marks::Marker;
use crate::refused::Refused;
use crate::written::Written;

#[derive(Debug)]
pub(crate) struct Schema;

impl Embedding for Schema {
    fn embedding(item: Item, files: &impl Files, base: &Location) -> Result<Written, Refused> {
        let sql = Filed::read(&item, Marker::Schema, files, base)?;
        let name = item.name;
        let expansion = quote! {
            impl ::store_ports::Schema for #name {
                fn sql() -> ::store_ports::Sql {
                    ::store_ports::Sql::new(#sql)
                }
            }
        };
        Ok(expansion.into())
    }
}
