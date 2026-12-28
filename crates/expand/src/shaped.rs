use std::mem;

use proc_macro2::TokenStream;
use quote::quote;
use syn::{Data, DeriveInput, Error, Fields, Ident, Type, WherePredicate, parse_quote};

use crate::{Expansion, Input};

#[derive(Debug)]
pub struct Shaped;

impl Shaped {
    const UNSHAPED: &'static str = "a schema is made from named fields, one wrapped value or bare variants";

    fn schema(input: &DeriveInput) -> syn::Result<TokenStream> {
        let unshaped = || Error::new_spanned(&input.ident, Shaped::UNSHAPED);
        match &input.data {
            Data::Struct(shape) => match &shape.fields {
                Fields::Named(fields) => {
                    let names = fields.named.iter().filter_map(|field| field.ident.as_ref()).map(Ident::to_string);
                    let types = fields.named.iter().map(|field| &field.ty);
                    Ok(quote! {
                        ::json_ports::Schema::object(::std::collections::BTreeMap::from([
                            #((#names, <#types as ::json_ports::Shaped>::schema())),*
                        ]))
                    })
                }
                Fields::Unnamed(fields) => {
                    let types: Vec<&Type> = fields.unnamed.iter().map(|field| &field.ty).collect();
                    match types.as_slice() {
                        [wrapped] => Ok(quote!(<#wrapped as ::json_ports::Shaped>::schema())),
                        _ => Err(unshaped()),
                    }
                }
                Fields::Unit => Err(unshaped()),
            },
            Data::Enum(shape) if shape.variants.iter().all(|variant| matches!(variant.fields, Fields::Unit)) => {
                let name = &input.ident;
                let variants = shape.variants.iter().map(|variant| &variant.ident);
                Ok(quote! {
                    ::json_ports::Schema::Word {
                        words: ::std::vec![#(::std::string::String::from(#name::#variants.as_ref())),*],
                    }
                })
            }
            Data::Enum(_) | Data::Union(_) => Err(unshaped()),
        }
    }
}

impl Expansion for Input<Shaped> {
    fn expansion(self) -> syn::Result<TokenStream> {
        let mut input = self.into_inner();
        let schema = Shaped::schema(&input)?;
        let parameters: Vec<Ident> = input.generics.type_params().map(|parameter| parameter.ident.clone()).collect();
        let bounded =
            parameters.iter().map(|parameter| -> WherePredicate { parse_quote!(#parameter: ::json_ports::Shaped) });
        let predicates = &mut input.generics.make_where_clause().predicates;
        *predicates = mem::take(predicates).into_iter().chain(bounded).collect();
        let name = &input.ident;
        let (implemented, arguments, bounds) = input.generics.split_for_impl();
        Ok(quote! {
            impl #implemented ::json_ports::Shaped for #name #arguments #bounds {
                fn schema() -> ::json_ports::Schema {
                    #schema
                }
            }
        })
    }
}
