use std::mem;

use proc_macro2::TokenStream;
use quote::quote;
use syn::{Data, DeriveInput, Fields, Type, WherePredicate, parse_quote};

use crate::{Expansion, Input};

#[derive(Debug)]
pub struct Ours;

#[derive(Debug)]
pub struct Foreign;

impl Ours {
    fn fields(fields: &Fields) -> impl Iterator<Item = &Type> {
        fields.iter().map(|field| &field.ty)
    }

    fn held(data: &Data) -> Vec<&Type> {
        match data {
            Data::Struct(shape) => Ours::fields(&shape.fields).collect(),
            Data::Enum(shape) => shape.variants.iter().flat_map(|variant| Ours::fields(&variant.fields)).collect(),
            Data::Union(shape) => shape.fields.named.iter().map(|field| &field.ty).collect(),
        }
    }

    fn origin(input: &DeriveInput, origin: &TokenStream, held: &[&Type]) -> TokenStream {
        let name = &input.ident;
        let mut generics = input.generics.clone();
        let predicates = &mut generics.make_where_clause().predicates;
        let bounded = held
            .iter()
            .map(|field| -> WherePredicate { parse_quote!(#field: ::json_ports::Provenance<Origin = #origin>) });
        *predicates = mem::take(predicates).into_iter().chain(bounded).collect();
        let (implemented, arguments, bounds) = generics.split_for_impl();
        quote! {
            impl #implemented ::json_ports::Provenance for #name #arguments #bounds {
                type Origin = #origin;
            }
        }
    }
}

impl Expansion for Input<Ours> {
    fn expansion(self) -> syn::Result<TokenStream> {
        let input = self.into_inner();
        Ok(Ours::origin(&input, &quote!(::json_ports::Ours), &Ours::held(&input.data)))
    }
}

impl Expansion for Input<Foreign> {
    fn expansion(self) -> syn::Result<TokenStream> {
        let input = self.into_inner();
        Ok(Ours::origin(&input, &quote!(::json_ports::Foreign), &[]))
    }
}
