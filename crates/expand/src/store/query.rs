mod bound;
mod typed;

use proc_macro2::TokenStream;
use quote::{ToTokens, quote};
use syn::parse::{Parse, ParseStream};
use syn::punctuated::Punctuated;
use syn::{DeriveInput, Error, Fields, LitStr, Token, Type};

use file_ports::Files;

use crate::store::cache::{Entry, Unexpanded};
use bound::Bound;
use typed::{ColumnName, Typed};

#[derive(Debug)]
pub struct Statement {
    input: DeriveInput,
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

    #[must_use]
    pub fn read(tokens: TokenStream, files: &impl Files) -> TokenStream {
        match syn::parse2::<Statement>(tokens).and_then(|statement| statement.expansion(files)) {
            Ok(expansion) => expansion,
            Err(error) => error.to_compile_error(),
        }
    }

    fn expansion(self, files: &impl Files) -> syn::Result<TokenStream> {
        let Statement { input, row, source, bounds } = self;
        let failed = |unexpanded: Unexpanded| Error::new(source.span(), unexpanded);
        let entry: Entry<ColumnName> = Entry::found(&source.value(), files).map_err(failed)?;
        entry.bound(bounds.len()).map_err(failed)?;
        let sql = LitStr::new(&source.value(), source.span());
        let (names, bound) = (bounds.iter().map(Bound::name), bounds.iter().map(Bound::column));
        let (encode, raw) = (quote!(::store_ports::IntoArgument::into_argument), quote!(::store_ports::Column));
        let values = quote!(::std::vec![#(#encode(<#bound as #raw>::raw(#names))),*]);
        let returned = row.as_ref().map_or_else(|| quote!(()), ToTokens::to_token_stream);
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
                    let decoded = quote!(::store_ports::FromValue);
                    let (idents, kinds) = (typed.iter().map(Typed::ident), typed.iter().map(Typed::column));
                    quote! {
                        #read(#sql, #values, |values: &mut #taken| {
                            type __Raw = <#columns as #rows>::Raw;
                            let raw = __Raw {
                                #(#idents: ::core::convert::Into::into(
                                    <#kinds as #decoded>::from_value(values.taken()?)?
                                ),)*
                            };
                            <#columns as #rows>::from_raw(raw)
                        })
                    }
                })
            },
        )?;
        let name = &input.ident;
        let fields = bounds.iter().map(Bound::name);
        let (implemented, arguments, clause) = input.generics.split_for_impl();
        Ok(quote! {
            impl #implemented ::store_ports::Statement for #name #arguments #clause {
                type Row = #returned;

                fn prepared(&self) -> ::store_ports::Prepared<#returned> {
                    let #name { #(#fields,)* } = self;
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

impl Parse for Statement {
    fn parse(input: ParseStream<'_>) -> syn::Result<Statement> {
        let derived = input.parse::<DeriveInput>()?;
        let marked = derived.attrs.iter().find(|attribute| attribute.path().is_ident(Statement::ATTRIBUTE));
        let unmarked = || Error::new_spanned(&derived.ident, Statement::UNMARKED);
        let said = marked.ok_or_else(unmarked)?.parse_args_with(Punctuated::<Said, Token![,]>::parse_terminated)?;
        let source = said.iter().find_map(|each| match each {
            Said::Source(source) => Some(source.clone()),
            Said::Row(_) => None,
        });
        let row = said.into_iter().find_map(|each| match each {
            Said::Row(row) => Some(*row),
            Said::Source(_) => None,
        });
        let bounds = match &derived.data {
            syn::Data::Struct(data) => match &data.fields {
                Fields::Named(named) => named.named.iter().map(Bound::of).collect::<syn::Result<Vec<Bound>>>(),
                Fields::Unit => Ok(Vec::new()),
                Fields::Unnamed(unnamed) => Err(Error::new_spanned(unnamed, Statement::UNNAMED)),
            },
            syn::Data::Enum(_) | syn::Data::Union(_) => Err(Error::new_spanned(&derived.ident, Statement::UNNAMED)),
        }?;
        Ok(Statement { source: source.ok_or_else(unmarked)?, row, bounds, input: derived })
    }
}
