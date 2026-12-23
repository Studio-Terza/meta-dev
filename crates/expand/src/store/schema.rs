use file_ports::{Files, Location, Text};
use quote::quote;

use crate::expansion::Embedding;
use crate::item::Item;
use crate::marks::{Marker, Worded};
use crate::refused::Refused;
use crate::written::Written;

#[derive(Debug)]
pub(crate) struct Schema;

#[derive(Debug, thiserror::Error)]
enum Refusal {
    #[error("a schema names the file holding its statements: #[schema(\"schema.sql\")]")]
    Unmarked,
}

impl Embedding for Schema {
    fn embedding(item: Item, files: &impl Files, base: &Location) -> Result<Written, Refused> {
        let Item { name, marks, .. } = item;
        let named: Vec<Worded> = marks.read(Marker::Schema)?;
        let relative = named.first().ok_or_else(|| Refused::at(&name, Refusal::Unmarked))?;
        let text =
            files.read_text(&base.join(&Text::from(relative))).map_err(|unread| Refused::at(relative, unread))?;
        let sql = text.as_ref();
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
