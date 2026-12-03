mod bound;
mod ignored;
mod typed;

use proc_macro2::TokenStream;
use quote::quote;
use syn::parse::{Parse, ParseStream};
use syn::punctuated::Punctuated;
use syn::{LitStr, Token, Type};

use file_ports::Files;

use crate::store::cache::{Entry, Unexpanded};
use bound::Bound;
use ignored::Ignored;
use invariants::Ignoring;
use typed::{ColumnName, Typed};

#[derive(Debug)]
pub struct Query {
    row: Option<Type>,
    source: LitStr,
    bounds: Punctuated<Bound, Token![,]>,
}

impl Query {
    #[must_use]
    pub fn read(tokens: TokenStream, files: &impl Files) -> TokenStream {
        match syn::parse2::<Query>(tokens).and_then(|query| query.expansion(files)) {
            Ok(expansion) => expansion,
            Err(error) => error.to_compile_error(),
        }
    }

    fn expansion(self, files: &impl Files) -> syn::Result<TokenStream> {
        let Query { row, source, bounds } = self;
        let failed = |unexpanded: Unexpanded| syn::Error::new(source.span(), unexpanded);
        let entry: Entry<ColumnName> = Entry::found(&source.value(), files).map_err(failed)?;
        entry.bound(bounds.len()).map_err(failed)?;
        let sql = LitStr::new(&source.value(), source.span());
        let arguments: Vec<TokenStream> = bounds.iter().map(Bound::encoded).collect();
        let values = quote!(::std::vec![#(#arguments),*]);
        let prepared = row.map_or_else(
            || {
                let written = quote!(::store_ports::Prepared::written);
                Ok(quote!(#written(#sql, #values)))
            },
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
        Ok(prepared)
    }
}

impl Query {
    fn row(input: ParseStream<'_>) -> syn::Result<Option<Type>> {
        input.fork().parse::<LitStr>().ignoring(Ignored::RowTypeFirst).map_or_else(
            || {
                let row = input.parse::<Type>()?;
                input.parse::<Token![,]>()?;
                Ok(Some(row))
            },
            |_| Ok(None),
        )
    }
}

impl Parse for Query {
    fn parse(input: ParseStream<'_>) -> syn::Result<Query> {
        let row = Query::row(input)?;
        let source = input.parse()?;
        input.parse::<Option<Token![,]>>()?;
        let bounds = Punctuated::parse_terminated(input)?;
        Ok(Query { row, source, bounds })
    }
}
