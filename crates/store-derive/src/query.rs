mod bound;
mod typed;

use expand::Expansion;
use proc_macro2::TokenStream;
use quote::{ToTokens, quote};
use syn::parse::{Parse, ParseStream};
use syn::punctuated::Punctuated;
use syn::{DeriveInput, Error, Fields, LitStr, Token, Type};

use crate::cache::{Entry, Unexpanded};
use bound::Bound;
use typed::{ColumnName, Typed};

#[derive(Debug)]
pub struct Statement {
    row: Option<Type>,
    source: LitStr,
    bounds: Vec<Bound>,
}

#[derive(Debug)]
enum Said {
    Source(LitStr),
    Row(Box<Type>),
}

impl Statement {
    const ATTRIBUTE: &'static str = "statement";
    const ROW: &'static str = "Row";
    const UNMARKED: &'static str =
        "a statement names its SQL: #[statement(\"SQL\")], or #[statement(\"SQL\", Row = Type)]";
    const UNNAMED: &'static str = "a statement binds its parameters from named fields, in order";

    fn declared(input: &DeriveInput) -> syn::Result<Statement> {
        let marked = input.attrs.iter().find(|attribute| attribute.path().is_ident(Statement::ATTRIBUTE));
        let unmarked = || Error::new_spanned(&input.ident, Statement::UNMARKED);
        let said = marked.ok_or_else(unmarked)?.parse_args_with(Punctuated::<Said, Token![,]>::parse_terminated)?;
        let source = said.iter().find_map(|each| match each {
            Said::Source(source) => Some(source.clone()),
            Said::Row(_) => None,
        });
        let row = said.into_iter().find_map(|each| match each {
            Said::Row(row) => Some(*row),
            Said::Source(_) => None,
        });
        let bounds = match &input.data {
            syn::Data::Struct(data) => match &data.fields {
                Fields::Named(named) => named.named.iter().map(Bound::of).collect::<syn::Result<Vec<Bound>>>(),
                Fields::Unit => Ok(Vec::new()),
                Fields::Unnamed(unnamed) => Err(Error::new_spanned(unnamed, Statement::UNNAMED)),
            },
            syn::Data::Enum(_) | syn::Data::Union(_) => Err(Error::new_spanned(&input.ident, Statement::UNNAMED)),
        }?;
        Ok(Statement { source: source.ok_or_else(unmarked)?, row, bounds })
    }
}

impl Expansion for Statement {
    fn expansion(input: DeriveInput) -> syn::Result<TokenStream> {
        let Statement { row, source, bounds } = Statement::declared(&input)?;
        let failed = |unexpanded: Unexpanded| Error::new(source.span(), unexpanded);
        let found = Entry::<ColumnName>::found(&source.value());
        let entry = found.and_then(|entry| entry.bound(&bounds)).map_err(failed)?;
        let sql = LitStr::new(&source.value(), source.span());
        let encoded: Vec<TokenStream> = bounds.iter().map(Bound::encoded).collect();
        let values = quote!([#(#encoded),*]);
        let returned = row.as_ref().map_or_else(|| quote!(::store_ports::Written), ToTokens::to_token_stream);
        let prepared = row.map_or_else(
            || Ok(quote!(::store_ports::Prepared::written(#sql, #values))),
            |columns| {
                let described = entry.columns();
                let columned: syn::Result<Vec<Typed>> =
                    described.iter().map(|column| Typed::described(column, source.span())).collect();
                columned.map(|typed| {
                    let read = quote!(::store_ports::Prepared::read);
                    let taken = quote!(::store_ports::Values);
                    let rows = quote!(::store_ports::Columns);
                    quote! {
                        #read(#sql, #values, |values: &mut #taken| {
                            type __Raw = <#columns as #rows>::Raw;
                            let raw = __Raw { #(#typed)* };
                            <#columns as #rows>::from_raw(raw)
                        })
                    }
                })
            },
        )?;
        let name = &input.ident;
        let (implemented, arguments, clause) = input.generics.split_for_impl();
        Ok(quote! {
            impl #implemented ::store_ports::Statement for #name #arguments #clause {
                type Row = #returned;

                fn prepared(&self) -> ::store_ports::Prepared<#returned> {
                    #prepared
                }
            }
        })
    }
}

impl Parse for Said {
    fn parse(input: ParseStream<'_>) -> syn::Result<Said> {
        input.parse::<Option<LitStr>>()?.map_or_else(
            || {
                let key = input.parse::<syn::Ident>()?;
                input.parse::<Token![=]>()?;
                let row = Said::Row(Box::new(input.parse::<Type>()?));
                (key == Statement::ROW).then_some(row).ok_or_else(|| Error::new(key.span(), Statement::UNMARKED))
            },
            |source| Ok(Said::Source(source)),
        )
    }
}
