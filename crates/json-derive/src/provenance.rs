use proc_macro2::TokenStream;
use quote::{ToTokens, quote};
use syn::parse::{Parse, ParseStream};
use syn::{Data, DeriveInput, Field, Generics, Ident, Type};

#[derive(Debug)]
pub struct Ours {
    ident: Ident,
    generics: Generics,
    held: Vec<Type>,
}

#[derive(Debug)]
pub struct Foreign {
    ident: Ident,
    generics: Generics,
}

impl Parse for Ours {
    fn parse(input: ParseStream<'_>) -> syn::Result<Ours> {
        let DeriveInput { ident, generics, data, .. } = input.parse()?;
        let fields: Vec<Field> = match data {
            Data::Struct(shape) => shape.fields.into_iter().collect(),
            Data::Enum(shape) => shape.variants.into_iter().flat_map(|variant| variant.fields).collect(),
            Data::Union(shape) => shape.fields.named.into_iter().collect(),
        };
        Ok(Ours { ident, generics, held: fields.into_iter().map(|field| field.ty).collect() })
    }
}

impl Parse for Foreign {
    fn parse(input: ParseStream<'_>) -> syn::Result<Foreign> {
        input.parse().map(|DeriveInput { ident, generics, .. }| Foreign { ident, generics })
    }
}

impl ToTokens for Ours {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        let Ours { ident, generics, held } = self;
        let (implemented, arguments, _) = generics.split_for_impl();
        let predicates = generics.where_clause.iter().flat_map(|bounds| &bounds.predicates);
        quote! {
            impl #implemented ::json_ports::Provenance for #ident #arguments
            where
                #(#predicates,)*
                #(#held: ::json_ports::Provenance<Origin = ::json_ports::Ours>,)*
            {
                type Origin = ::json_ports::Ours;
            }
        }
        .to_tokens(tokens);
    }
}

impl ToTokens for Foreign {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        let Foreign { ident, generics } = self;
        let (implemented, arguments, bounds) = generics.split_for_impl();
        quote! {
            impl #implemented ::json_ports::Provenance for #ident #arguments #bounds {
                type Origin = ::json_ports::Foreign;
            }
        }
        .to_tokens(tokens);
    }
}
