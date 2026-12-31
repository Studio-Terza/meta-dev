use proc_macro2::TokenStream;
use quote::{ToTokens, quote};
use syn::parse::{Parse, ParseStream};
use syn::{Error, Field, Fields, Ident, Item, ItemStruct, Type};

#[derive(Debug)]
pub struct Newtype {
    ident: Ident,
    inner: Type,
}

#[derive(Debug)]
pub struct Display {
    ident: Ident,
}

#[derive(Debug)]
pub struct Deserialize {
    ident: Ident,
}

#[derive(Debug)]
pub struct Serialize {
    ident: Ident,
}

#[derive(Debug)]
pub enum Arbitrary {
    Wrapped(Box<Newtype>),
    Listed { ident: Ident, variants: Vec<Ident> },
}

impl Newtype {
    const REFUSED: &'static str = "a newtype is a tuple struct with exactly one field";
}

impl Arbitrary {
    const REFUSED: &'static str = "a generated type is a newtype, or an enum of bare variants";
}

impl TryFrom<ItemStruct> for Newtype {
    type Error = Error;

    fn try_from(ItemStruct { ident, fields, .. }: ItemStruct) -> syn::Result<Newtype> {
        match <[Field; 1]>::try_from(Vec::from_iter(fields)) {
            Ok([Field { ident: None, ty, .. }]) => Ok(Newtype { ident, inner: ty }),
            Ok([Field { ident: Some(_), .. }]) | Err(_) => Err(Error::new_spanned(ident, Newtype::REFUSED)),
        }
    }
}

impl Parse for Newtype {
    fn parse(input: ParseStream<'_>) -> syn::Result<Newtype> {
        input.parse::<ItemStruct>().and_then(Newtype::try_from)
    }
}

impl Parse for Display {
    fn parse(input: ParseStream<'_>) -> syn::Result<Display> {
        input.parse().map(|Newtype { ident, .. }| Display { ident })
    }
}

impl Parse for Deserialize {
    fn parse(input: ParseStream<'_>) -> syn::Result<Deserialize> {
        input.parse().map(|Newtype { ident, .. }| Deserialize { ident })
    }
}

impl Parse for Serialize {
    fn parse(input: ParseStream<'_>) -> syn::Result<Serialize> {
        input.parse().map(|Newtype { ident, .. }| Serialize { ident })
    }
}

impl Parse for Arbitrary {
    fn parse(input: ParseStream<'_>) -> syn::Result<Arbitrary> {
        match input.parse()? {
            Item::Struct(shape) => Newtype::try_from(shape).map(Box::new).map(Arbitrary::Wrapped),
            Item::Enum(shape) => {
                let bare = shape.variants.into_iter().map(|variant| match variant.fields {
                    Fields::Unit => Ok(variant.ident),
                    Fields::Named(_) | Fields::Unnamed(_) => Err(Error::new_spanned(variant, Arbitrary::REFUSED)),
                });
                bare.collect::<syn::Result<_>>().map(|variants| Arbitrary::Listed { ident: shape.ident, variants })
            }
            other => Err(Error::new_spanned(other, Arbitrary::REFUSED)),
        }
    }
}

impl ToTokens for Newtype {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        let Newtype { ident, inner } = self;
        quote! {
            impl ::newtype::Newtype for #ident {
                type Inner = #inner;

                fn new(inner: Self::Inner) -> Self {
                    Self(inner)
                }
            }
        }
        .to_tokens(tokens);
    }
}

impl ToTokens for Display {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        let Display { ident } = self;
        quote! {
            impl ::core::fmt::Display for #ident {
                fn fmt(&self, formatter: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                    ::core::fmt::Display::fmt(&self.0, formatter)
                }
            }
        }
        .to_tokens(tokens);
    }
}

impl ToTokens for Deserialize {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        let Deserialize { ident } = self;
        quote! {
            impl<'arriving> ::serde::Deserialize<'arriving> for #ident {
                fn deserialize<Arriving: ::serde::Deserializer<'arriving>>(
                    arriving: Arriving,
                ) -> ::core::result::Result<Self, Arriving::Error> {
                    ::serde::Deserialize::deserialize(arriving).map(Self)
                }
            }
        }
        .to_tokens(tokens);
    }
}

impl ToTokens for Serialize {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        let Serialize { ident } = self;
        quote! {
            impl ::json_ports::Provenance for #ident {
                type Origin = ::json_ports::Ours;
            }

            impl ::serde::Serialize for #ident {
                fn serialize<Leaving: ::serde::Serializer>(
                    &self,
                    leaving: Leaving,
                ) -> ::core::result::Result<Leaving::Ok, Leaving::Error> {
                    ::serde::Serialize::serialize(&self.0, leaving)
                }
            }
        }
        .to_tokens(tokens);
    }
}

impl ToTokens for Arbitrary {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        let (ident, drawn) = match self {
            Arbitrary::Wrapped(wrapped) => {
                let Newtype { ident, inner } = wrapped.as_ref();
                let any = quote!(::proptest::arbitrary::any::<#inner>());
                (ident, quote!(::proptest::strategy::Strategy::prop_map(#any, Self)))
            }
            Arbitrary::Listed { ident, variants } => {
                (ident, quote!(::proptest::strategy::Union::new([#(::proptest::strategy::Just(Self::#variants)),*])))
            }
        };
        quote! {
            impl ::proptest::arbitrary::Arbitrary for #ident {
                type Parameters = ();
                type Strategy = ::proptest::strategy::BoxedStrategy<Self>;

                fn arbitrary_with((): Self::Parameters) -> Self::Strategy {
                    ::proptest::strategy::Strategy::boxed(#drawn)
                }
            }
        }
        .to_tokens(tokens);
    }
}
