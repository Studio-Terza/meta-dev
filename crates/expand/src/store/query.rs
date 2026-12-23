mod typed;

use file_ports::{Files, Location, Text};
use quote::quote;
use syn::parse::{Parse, ParseStream};
use syn::{Error, Token};

use crate::expansion::Embedding;
use crate::item::{Fields, Item, Shape};
use crate::marks::{Marker, Settings, Worded};
use crate::named::Named;
use crate::refused::Refused;
use crate::store::cache::{Bound, Entry};
use crate::typed::Typed;
use crate::written::Written;
use typed::Columned;

#[derive(Debug)]
pub(crate) struct Statement;

#[derive(Debug)]
struct Stated {
    source: Worded,
    settings: Settings<Setting>,
}

#[derive(strum::Display, strum::VariantArray, Clone, Copy, Debug, PartialEq, Eq)]
enum Setting {
    Row,
}

#[derive(Debug, thiserror::Error)]
enum Refusal {
    #[error("a statement names its SQL: #[statement(\"SQL\")], or #[statement(\"SQL\", Row = Type)]")]
    Unmarked,
    #[error("a statement binds its parameters from named fields, in order")]
    Unnamed,
}

impl Parse for Stated {
    fn parse(input: ParseStream<'_>) -> Result<Stated, Error> {
        let source = input.parse().map_err(|_unread| input.error(Refusal::Unmarked))?;
        input.parse::<Option<Token![,]>>()?;
        Ok(Stated { source, settings: input.parse()? })
    }
}

impl Embedding for Statement {
    fn embedding(item: Item, files: &impl Files, base: &Location) -> Result<Written, Refused> {
        let Item { name, own, marks, generic, shape, .. } = item;
        let marked: Vec<Stated> = marks.read(Marker::Statement)?;
        let stated = marked.into_iter().next().ok_or_else(|| Refused::at(&name, Refusal::Unmarked))?;
        let Stated { source, settings } = stated;
        let Shape::Struct(Fields::Named(fields)) = shape else { return Err(Refused::at(&name, Refusal::Unnamed)) };
        let (names, columns): (Vec<Named>, Vec<Typed>) =
            fields.into_iter().map(|field| (field.name, field.held.lent())).unzip();
        let found = Entry::found(&Text::from(&source), files, base);
        let described = found
            .and_then(|entry| entry.columns(Bound::from(names.as_slice())))
            .map_err(|unexpanded| Refused::at(&source, unexpanded))?;
        let row: Option<Typed> = settings.valued(Setting::Row)?;
        let sql = quote!(::store_ports::Sql::new(#source));
        let values = quote! {
            ::std::vec![#(::store_ports::Value::from(<#columns as ::store_ports::Column>::raw(#names))),*]
        };
        let (returned, prepared) = match row {
            None => (quote!(()), quote!(::store_ports::Prepared::written(#sql, #values))),
            Some(read) => {
                let typed: Vec<Columned> = described
                    .iter()
                    .map(|column| Columned::try_from(column).map_err(|untyped| Refused::at(&source, untyped)))
                    .collect::<Result<_, _>>()?;
                let prepared = quote! {
                    ::store_ports::Prepared::read(#sql, #values, |values: &mut ::store_ports::Values| {
                        type __Raw = <#read as ::store_ports::Columns>::Raw;
                        let raw = __Raw { #(#typed)* };
                        <#read as ::store_ports::Columns>::from_raw(raw)
                    })
                };
                (quote!(#read), prepared)
            }
        };
        let body = quote! {
            type Row = #returned;

            fn prepared(&self) -> ::store_ports::Prepared<#returned> {
                let #name { #(#names,)* } = self;
                #prepared
            }
        };
        Ok(generic.implemented(&quote!(::store_ports::Statement for #own), &body))
    }
}
