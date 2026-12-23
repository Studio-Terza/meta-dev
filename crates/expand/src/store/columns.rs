use quote::{format_ident, quote};

use crate::expansion::Expansion;
use crate::item::{Fields, Item, Shape};
use crate::named::Named;
use crate::refused::Refused;
use crate::typed::Typed;
use crate::written::Written;

#[derive(Debug)]
pub(crate) struct Columns;

#[derive(Debug, thiserror::Error)]
enum Refusal {
    #[error("a row of columns is a struct with named fields")]
    Unnamed,
}

impl Expansion for Columns {
    fn expansion(item: Item) -> Result<Written, Refused> {
        let Item { name: row, visible: shown, shape, .. } = item;
        let Shape::Struct(Fields::Named(fields)) = &shape else { return Err(Refused::at(&row, Refusal::Unnamed)) };
        let raw = format_ident!("{}Raw", row);
        let visible = fields.iter().map(|field| &field.visible);
        let names: Vec<&Named> = fields.iter().map(|field| &field.name).collect();
        let columns: Vec<&Typed> = fields.iter().map(|field| &field.held).collect();
        let expansion = quote! {
            #[derive(Debug)]
            #shown struct #raw {
                #(#visible #names: <#columns as ::store_ports::Column>::Raw,)*
            }

            impl ::store_ports::Columns for #row {
                type Raw = #raw;

                fn from_raw(raw: #raw) -> ::core::result::Result<#row, ::store_ports::ColumnFailure> {
                    ::core::result::Result::Ok(#row {
                        #(#names: <#columns as ::store_ports::Column>::from_raw(raw.#names)?,)*
                    })
                }
            }
        };
        Ok(expansion.into())
    }
}
