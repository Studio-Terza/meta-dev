use std::{iter, mem};

use proc_macro2::TokenStream;
use quote::quote;
use syn::{DeriveInput, GenericParam, Generics, Ident, LifetimeParam, WherePredicate, parse_quote};

use super::only_field::OnlyField;
use crate::newtype::marked::Marked;
use crate::newtype::settings::{Checking, Settings};
use crate::{Expansion, Input};

#[derive(Debug)]
pub struct Wrapped {
    ident: Ident,
    generics: Generics,
    field: OnlyField,
    settings: Settings,
}

impl<Shape> TryFrom<Input<Shape>> for Wrapped {
    type Error = syn::Error;

    fn try_from(input: Input<Shape>) -> syn::Result<Wrapped> {
        let DeriveInput { attrs, vis, ident, generics, data } = input.into_inner();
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
pub struct Strategy;

#[derive(Debug)]
pub struct Formatting;

#[derive(Debug)]
pub struct Deserializing;

#[derive(Debug)]
pub struct CheckedDeserializing;

#[derive(Debug)]
pub struct Serializing;

impl Constructors {
    fn chosen(checking: Checking, opened: TokenStream, guarded: TokenStream) -> TokenStream {
        match checking {
            Checking::Unchecked => opened,
            Checking::Checked => guarded,
        }
    }

    fn kind(checking: Checking) -> TokenStream {
        match checking {
            Checking::Unchecked => quote!(::newtype::kind::Unchecked),
            Checking::Checked => quote!(::newtype::kind::Checked),
        }
    }
}

impl Strategy {
    fn mapped(checking: Checking) -> TokenStream {
        match checking {
            Checking::Unchecked => quote! {
                ::proptest::strategy::Strategy::prop_map(inner, <Self as ::newtype::Newtype>::new)
            },
            Checking::Checked => quote! {
                ::proptest::strategy::Strategy::prop_filter_map(
                    inner,
                    "the check refuses this value",
                    |value| ::newtype::Ignoring::ignoring(Self::try_new(value), ::newtype::Ignored::Refused),
                )
            },
        }
    }
}

impl Deserializing {
    fn reading(
        wrapped: Wrapped,
        required: impl IntoIterator<Item = WherePredicate>,
        built: &TokenStream,
    ) -> TokenStream {
        let Wrapped { ident, generics, field, .. } = wrapped;
        let inner = field.inner();
        let (_, arguments, _) = generics.split_for_impl();
        let named = quote!(#ident #arguments);
        let borrowed = GenericParam::Lifetime(LifetimeParam::new(parse_quote!('newtype)));
        let params = iter::once(borrowed).chain(generics.params).collect();
        let mut borrowing = Generics { params, ..generics };
        let predicates = &mut borrowing.make_where_clause().predicates;
        *predicates = mem::take(predicates)
            .into_iter()
            .chain([parse_quote!(#inner: ::serde::Deserialize<'newtype>)])
            .chain(required)
            .collect();
        let (implemented, _, bounds) = borrowing.split_for_impl();
        quote! {
            impl #implemented ::serde::Deserialize<'newtype> for #named #bounds {
                fn deserialize<Arriving: ::serde::Deserializer<'newtype>>(
                    arriving: Arriving,
                ) -> ::core::result::Result<Self, Arriving::Error> {
                    let read = <#inner as ::serde::Deserialize<'newtype>>::deserialize(arriving);
                    #built
                }
            }
        }
    }
}

impl Expansion for Input<Constructors> {
    fn expansion(self) -> syn::Result<TokenStream> {
        let wrapped = Wrapped::try_from(self)?;
        let name = &wrapped.ident;
        let (implemented, arguments, bounds) = wrapped.generics.split_for_impl();
        let member = wrapped.field.member();
        let inner = wrapped.field.inner();
        let marked = Marked::new(name, &wrapped.generics);
        let opened_store = marked.stored(&quote!(::newtype::Inner));
        let guarded_store = marked.stored(&quote!(::newtype::Validated));
        let opened = quote! {
            #opened_store

            impl #implemented #name #arguments #bounds {
                #[must_use]
                pub const fn new(inner: #inner) -> Self {
                    Self { #member: inner }
                }
            }

            impl #implemented ::newtype::Newtype for #name #arguments #bounds {
                fn new(inner: Self::Inner) -> Self {
                    Self { #member: inner }
                }
            }
        };
        let guarded = quote! {
            #guarded_store

            impl #implemented #name #arguments #bounds {
                pub fn try_new(inner: #inner) -> ::core::result::Result<Self, <Self as ::newtype::Checked>::Error> {
                    <Self as ::newtype::Guarded>::try_new(inner)
                }

                #[must_use]
                pub fn into_inner(self) -> #inner {
                    self.#member
                }
            }

            impl #implemented ::newtype::Guarded for #name #arguments #bounds {
                fn try_new(inner: #inner) -> ::core::result::Result<Self, <Self as ::newtype::Checked>::Error> {
                    <Self as ::newtype::Checked>::checked(&inner)?;
                    ::core::result::Result::Ok(Self { #member: inner })
                }
            }
        };
        let entry = Constructors::chosen(wrapped.settings.checking(), opened, guarded);
        let kind = Constructors::kind(wrapped.settings.checking());
        Ok(quote! {
            #entry

            impl #implemented ::newtype::kind::Validity for #name #arguments #bounds {
                type Kind = #kind;
            }

            impl #implemented ::newtype::Wrapping for #name #arguments #bounds {
                type Inner = #inner;

                fn into_inner(self) -> Self::Inner {
                    self.#member
                }

                fn inner(&self) -> &Self::Inner {
                    &self.#member
                }
            }
        })
    }
}

impl Expansion for Input<Strategy> {
    fn expansion(self) -> syn::Result<TokenStream> {
        let mut wrapped = Wrapped::try_from(self)?;
        let name = &wrapped.ident;
        let inner = wrapped.field.inner();
        let required = wrapped.settings.required(inner);
        let predicates = &mut wrapped.generics.make_where_clause().predicates;
        *predicates = mem::take(predicates).into_iter().chain(required).collect();
        let (implemented, arguments, bounds) = wrapped.generics.split_for_impl();
        let mapped = Strategy::mapped(wrapped.settings.checking());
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

impl Expansion for Input<Formatting> {
    fn expansion(self) -> syn::Result<TokenStream> {
        let wrapped = Wrapped::try_from(self)?;
        let name = &wrapped.ident;
        let inner = wrapped.field.inner();
        let member = wrapped.field.member();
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

impl Expansion for Input<Deserializing> {
    fn expansion(self) -> syn::Result<TokenStream> {
        Ok(Deserializing::reading(
            Wrapped::try_from(self)?,
            [],
            &quote!(::core::result::Result::map(read, <Self as ::newtype::Newtype>::new)),
        ))
    }
}

impl Expansion for Input<CheckedDeserializing> {
    fn expansion(self) -> syn::Result<TokenStream> {
        Ok(Deserializing::reading(
            Wrapped::try_from(self)?,
            [parse_quote!(Self: ::newtype::Guarded)],
            &quote! {
                ::core::result::Result::and_then(read, |inner| {
                    ::core::result::Result::map_err(
                        <Self as ::newtype::Guarded>::try_new(inner),
                        <Arriving::Error as ::serde::de::Error>::custom,
                    )
                })
            },
        ))
    }
}

impl Expansion for Input<Serializing> {
    fn expansion(self) -> syn::Result<TokenStream> {
        let wrapped = Wrapped::try_from(self)?;
        let name = &wrapped.ident;
        let inner = wrapped.field.inner();
        let member = wrapped.field.member();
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
