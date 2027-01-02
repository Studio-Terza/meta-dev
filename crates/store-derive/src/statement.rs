use proc_macro2::TokenStream;
use quote::{ToTokens, quote};
use syn::parse::{Parse, ParseStream};
use syn::{Error, Ident, ItemStruct, LitStr, Token, Type};

use crate::cache::{Entry, Selected};

mod keyword {
    syn::custom_keyword!(Row);
}

#[derive(Debug)]
pub struct Statement {
    ident: Ident,
    fields: Vec<Ident>,
    said: Said,
    selected: Vec<Selected>,
}

#[derive(Debug)]
struct Said {
    sql: LitStr,
    row: Option<Type>,
}

impl Statement {
    const ATTRIBUTE: &'static str = "statement";
    const UNMARKED: &'static str =
        "a statement names its SQL: #[statement(\"SQL\")], or #[statement(\"SQL\", Row = Type)]";
    const UNNAMED: &'static str = "a statement binds its parameters from named fields, in order";
}

impl Parse for Statement {
    fn parse(input: ParseStream<'_>) -> syn::Result<Statement> {
        let ItemStruct { attrs, ident, fields, .. } = input.parse()?;
        let marked = attrs.iter().find(|attribute| attribute.path().is_ident(Statement::ATTRIBUTE));
        let said: Said = marked.ok_or_else(|| Error::new_spanned(&ident, Statement::UNMARKED))?.parse_args()?;
        let named = fields.into_iter().map(|field| match field.ident {
            Some(name) => Ok(name),
            None => Err(Error::new_spanned(field.ty, Statement::UNNAMED)),
        });
        let bound = named.collect::<syn::Result<Vec<Ident>>>()?;
        let entry = Entry::found(&said.sql.value()).and_then(|found| found.selected(&bound));
        let selected = entry.map_err(|unexpanded| Error::new(said.sql.span(), unexpanded))?;
        Ok(Statement { ident, fields: bound, said, selected })
    }
}

impl Parse for Said {
    fn parse(input: ParseStream<'_>) -> syn::Result<Said> {
        let sql = input.parse().map(|written: LitStr| LitStr::new(&written.value(), written.span()))?;
        let row = input.parse::<Option<Token![,]>>()?.map(|_| {
            input.parse::<keyword::Row>()?;
            input.parse::<Token![=]>()?;
            input.parse()
        });
        Ok(Said { sql, row: row.transpose()? })
    }
}

impl ToTokens for Statement {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        let Statement { ident, fields, said: Said { sql, row }, selected } = self;
        let values = quote!(::std::vec![#(::store_ports::Column::argument(&self.#fields)?),*]);
        let (returned, prepared) = match row {
            None => (quote!(::store_ports::Written), quote!(::store_ports::Prepared::written(#sql, #values))),
            Some(columns) => (
                columns.to_token_stream(),
                quote! {
                    ::store_ports::Prepared::read(#sql, #values, |values: &mut ::store_ports::Values| {
                        type __Raw = <#columns as ::store_ports::Columns>::Raw;
                        ::store_ports::Columns::from_raw(__Raw { #(#selected),* })
                    })
                },
            ),
        };
        quote! {
            impl ::store_ports::Statement for #ident {
                type Row = #returned;

                fn prepared(
                    &self,
                ) -> ::core::result::Result<::store_ports::Prepared<#returned>, ::store_ports::ColumnFailure> {
                    ::core::result::Result::Ok(#prepared)
                }
            }
        }
        .to_tokens(tokens);
    }
}
