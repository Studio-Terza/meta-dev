use std::{iter, mem};

use proc_macro2::TokenStream;
use quote::quote;
use syn::{DeriveInput, GenericParam, Generics, Ident, LifetimeParam, Member, parse_quote};

use super::OnlyField;
use crate::Expansion;
use crate::newtype::settings::{Checking, Settings};

#[derive(Debug)]
struct Wrapped {
    ident: Ident,
    generics: Generics,
    field: OnlyField,
    settings: Settings,
}

impl TryFrom<DeriveInput> for Wrapped {
    type Error = syn::Error;

    fn try_from(input: DeriveInput) -> syn::Result<Wrapped> {
        let DeriveInput { attrs, vis, ident, generics, data } = input;
        match OnlyField::taken(data) {
            Ok(field) => Settings::declared(&attrs).map(|settings| Wrapped { ident, generics, field, settings }),
            Err(refused) => Settings::declared(&attrs)
                .and_then(|_| Err(OnlyField::refused(DeriveInput { attrs, vis, ident, generics, data: refused }))),
        }
    }
}

#[derive(Debug)]
pub struct Constructors;

#[derive(Debug)]
pub struct Storing;

#[derive(Debug)]
pub struct Strategy;

#[derive(Debug)]
pub struct Formatting;

#[derive(Debug)]
pub struct Deserializing;

#[derive(Debug)]
pub struct Serializing;

impl Storing {
    fn built(checking: Checking, member: &Member) -> TokenStream {
        match checking {
            Checking::Unchecked => quote!(::core::result::Result::map(read, |inner| Self { #member: inner })),
            Checking::Checked => quote! {
                ::core::result::Result::and_then(read, |inner| {
                    ::core::result::Result::map_err(<Self as ::core::str::FromStr>::from_str(&inner), |refused| {
                        ::store_ports::ColumnFailure::Refused(::store_ports::Cause::told(&refused))
                    })
                })
            },
        }
    }
}

impl Strategy {
    fn mapped(checking: Checking, member: &Member) -> TokenStream {
        match checking {
            Checking::Unchecked => quote! {
                ::proptest::strategy::Strategy::prop_map(inner, |inner| Self { #member: inner })
            },
            Checking::Checked => quote! {
                ::proptest::strategy::Strategy::prop_filter_map(
                    inner,
                    "the check refuses this value",
                    |value| ::newtype::Ignoring::ignoring(
                        <Self as ::core::str::FromStr>::from_str(&value),
                        ::newtype::Ignored::Refused,
                    ),
                )
            },
        }
    }
}

impl Expansion for Constructors {
    fn expansion(input: DeriveInput) -> syn::Result<TokenStream> {
        let wrapped = Wrapped::try_from(input)?;
        let name = &wrapped.ident;
        let (implemented, arguments, bounds) = wrapped.generics.split_for_impl();
        let OnlyField { member, inner } = &wrapped.field;
        Ok(quote! {
            impl #implemented ::newtype::Newtype for #name #arguments #bounds {
                type Inner = #inner;

                fn new(inner: Self::Inner) -> Self {
                    Self { #member: inner }
                }
            }
        })
    }
}

impl Expansion for Storing {
    fn expansion(input: DeriveInput) -> syn::Result<TokenStream> {
        let wrapped = Wrapped::try_from(input)?;
        let name = &wrapped.ident;
        let (implemented, arguments, bounds) = wrapped.generics.split_for_impl();
        let OnlyField { member, inner } = &wrapped.field;
        let built = Storing::built(wrapped.settings.checking(), member);
        Ok(quote! {
            impl #implemented ::store_ports::Column for #name #arguments #bounds {
                type Raw = <#inner as ::store_ports::Column>::Raw;

                fn argument(&self) -> ::store_ports::Argument {
                    ::store_ports::Column::argument(&self.#member)
                }

                fn from_raw(raw: Self::Raw) -> ::core::result::Result<Self, ::store_ports::ColumnFailure> {
                    let read = <#inner as ::store_ports::Column>::from_raw(raw);
                    #built
                }
            }
        })
    }
}

impl Expansion for Strategy {
    fn expansion(input: DeriveInput) -> syn::Result<TokenStream> {
        let mut wrapped = Wrapped::try_from(input)?;
        let name = &wrapped.ident;
        let inner = &wrapped.field.inner;
        let required = wrapped.settings.required(inner);
        let predicates = &mut wrapped.generics.make_where_clause().predicates;
        *predicates = mem::take(predicates).into_iter().chain(required).collect();
        let (implemented, arguments, bounds) = wrapped.generics.split_for_impl();
        let mapped = Strategy::mapped(wrapped.settings.checking(), &wrapped.field.member);
        let parameters = wrapped.settings.parameters(inner);
        let source = wrapped.settings.source(inner);
        Ok(quote! {
            impl #implemented ::proptest::arbitrary::Arbitrary for #name #arguments #bounds {
                type Parameters = #parameters;
                type Strategy = ::proptest::strategy::BoxedStrategy<Self>;

                fn arbitrary_with(parameters: Self::Parameters) -> Self::Strategy {
                    #(#source)*
                    ::proptest::strategy::Strategy::boxed(#mapped)
                }
            }
        })
    }
}

impl Expansion for Formatting {
    fn expansion(input: DeriveInput) -> syn::Result<TokenStream> {
        let wrapped = Wrapped::try_from(input)?;
        let name = &wrapped.ident;
        let OnlyField { member, inner } = &wrapped.field;
        let mut generics = wrapped.generics;
        let predicates = &mut generics.make_where_clause().predicates;
        *predicates = mem::take(predicates).into_iter().chain([parse_quote!(#inner: ::core::fmt::Display)]).collect();
        let (implemented, arguments, bounds) = generics.split_for_impl();
        Ok(quote! {
            impl #implemented ::core::fmt::Display for #name #arguments #bounds {
                fn fmt(&self, formatter: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                    ::core::fmt::Display::fmt(&self.#member, formatter)
                }
            }
        })
    }
}

impl Expansion for Deserializing {
    fn expansion(input: DeriveInput) -> syn::Result<TokenStream> {
        let Wrapped { ident, generics, field, .. } = Wrapped::try_from(input)?;
        let OnlyField { member, inner } = &field;
        let (_, arguments, _) = generics.split_for_impl();
        let named = quote!(#ident #arguments);
        let borrowed = GenericParam::Lifetime(LifetimeParam::new(parse_quote!('newtype)));
        let params = iter::once(borrowed).chain(generics.params).collect();
        let mut borrowing = Generics { params, ..generics };
        let predicates = &mut borrowing.make_where_clause().predicates;
        *predicates =
            mem::take(predicates).into_iter().chain([parse_quote!(#inner: ::serde::Deserialize<'newtype>)]).collect();
        let (implemented, _, bounds) = borrowing.split_for_impl();
        Ok(quote! {
            impl #implemented ::serde::Deserialize<'newtype> for #named #bounds {
                fn deserialize<Arriving: ::serde::Deserializer<'newtype>>(
                    arriving: Arriving,
                ) -> ::core::result::Result<Self, Arriving::Error> {
                    let read = <#inner as ::serde::Deserialize<'newtype>>::deserialize(arriving);
                    ::core::result::Result::map(read, |inner| Self { #member: inner })
                }
            }
        })
    }
}

impl Expansion for Serializing {
    fn expansion(input: DeriveInput) -> syn::Result<TokenStream> {
        let wrapped = Wrapped::try_from(input)?;
        let name = &wrapped.ident;
        let OnlyField { member, inner } = &wrapped.field;
        let written = wrapped.generics.clone();
        let mut generics = wrapped.generics;
        let predicates = &mut generics.make_where_clause().predicates;
        *predicates = mem::take(predicates).into_iter().chain([parse_quote!(#inner: ::serde::Serialize)]).collect();
        let (owned, owned_arguments, owned_bounds) = written.split_for_impl();
        let (implemented, arguments, bounds) = generics.split_for_impl();
        Ok(quote! {
            impl #owned ::json_ports::Provenance for #name #owned_arguments #owned_bounds {
                type Origin = ::json_ports::Ours;
            }

            impl #implemented ::serde::Serialize for #name #arguments #bounds {
                fn serialize<Leaving: ::serde::Serializer>(
                    &self,
                    leaving: Leaving,
                ) -> ::core::result::Result<Leaving::Ok, Leaving::Error> {
                    ::serde::Serialize::serialize(&self.#member, leaving)
                }
            }
        })
    }
}
