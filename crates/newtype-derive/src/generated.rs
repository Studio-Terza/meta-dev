use expand::Expansion;
use proc_macro2::TokenStream;
use quote::quote;
use syn::{Data, DataEnum, DeriveInput, Error, Fields, Ident};

use crate::wrapped::Strategy;

#[derive(Debug)]
pub struct Generating;

impl Generating {
    const LADEN: &'static str = "a generated enum has only bare variants";

    fn enumerated(input: &DeriveInput, shape: &DataEnum) -> syn::Result<TokenStream> {
        let bare = shape.variants.iter().map(|variant| match variant.fields {
            Fields::Unit => Ok(&variant.ident),
            Fields::Named(_) | Fields::Unnamed(_) => Err(Error::new_spanned(variant, Generating::LADEN)),
        });
        let variants = bare.collect::<syn::Result<Vec<&Ident>>>()?;
        let name = &input.ident;
        let (implemented, arguments, bounds) = input.generics.split_for_impl();
        Ok(quote! {
            impl #implemented ::proptest::arbitrary::Arbitrary for #name #arguments #bounds {
                type Parameters = ();
                type Strategy = ::proptest::strategy::Union<::proptest::strategy::Just<Self>>;

                fn arbitrary_with((): Self::Parameters) -> Self::Strategy {
                    ::proptest::strategy::Union::new([#(::proptest::strategy::Just(Self::#variants)),*])
                }
            }
        })
    }
}

impl Expansion for Generating {
    fn expansion(input: DeriveInput) -> syn::Result<TokenStream> {
        match &input.data {
            Data::Enum(shape) => Generating::enumerated(&input, shape),
            Data::Struct(_) | Data::Union(_) => Strategy::expansion(input),
        }
    }
}
