use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::{Data, Error, Fields, GenericArgument, PathArguments, Type};

use crate::{Expansion, Input};

#[derive(Debug)]
pub struct Patch;

impl Patch {
    const UNNAMED: &'static str = "Patch derives on a struct of named fields";
    const MAP: &'static str = "BTreeMap";

    fn keyed(written: &Type) -> Option<Slot<'_>> {
        let Type::Path(path) = written else { return None };
        let last = path.path.segments.last().filter(|segment| segment.ident == Patch::MAP)?;
        let PathArguments::AngleBracketed(angled) = &last.arguments else { return None };
        let types: Vec<&Type> = angled
            .args
            .iter()
            .filter_map(|argument| match argument {
                GenericArgument::Type(argued) => Some(argued),
                _ => None,
            })
            .collect();
        let [key, state] = types.as_slice() else { return None };
        Some(Slot { key, state })
    }
}

#[derive(Debug)]
struct Slot<'field> {
    key: &'field Type,
    state: &'field Type,
}

impl Expansion for Input<Patch> {
    fn expansion(self) -> syn::Result<TokenStream> {
        let input = self.into_inner();
        let name = &input.ident;
        let patch = format_ident!("{name}Patch");
        let visibility = &input.vis;
        let Data::Struct(shape) = &input.data else { return Err(Error::new_spanned(name, Patch::UNNAMED)) };
        let Fields::Named(named) = &shape.fields else { return Err(Error::new_spanned(name, Patch::UNNAMED)) };
        let fields: Vec<_> = named.named.iter().filter_map(|field| Some((field.ident.as_ref()?, &field.ty))).collect();
        let declared = fields.iter().map(|(field, written)| {
            Patch::keyed(written).map_or_else(
                || quote!(#field: ::core::option::Option<#written>),
                |Slot { key, state }| quote!(#field: ::std::collections::BTreeMap<#key, ::core::option::Option<#state>>),
            )
        });
        let between = fields.iter().map(|(field, written)| {
            let last = quote! {
                #field: ::core::option::Option::Some(::core::clone::Clone::clone(&after.#field)).filter(|state| *state != before.#field)
            };
            Patch::keyed(written).map_or(last, |_keyed| quote! {
                #field: before.#field.keys().filter(|key| !after.#field.contains_key(*key))
                    .map(|key| (::core::clone::Clone::clone(key), ::core::option::Option::None))
                    .chain(after.#field.iter().filter(|(key, state)| before.#field.get(*key) != ::core::option::Option::Some(*state))
                        .map(|(key, state)| (::core::clone::Clone::clone(key), ::core::option::Option::Some(::core::clone::Clone::clone(state)))))
                    .collect()
            })
        });
        let acted = fields.iter().map(|(field, written)| {
            let last = quote! {
                if let ::core::option::Option::Some(state) = patch.#field { self.#field = state; }
            };
            Patch::keyed(written).map_or(last, |_keyed| {
                quote! {
                    {
                        let patched = patch.#field;
                        let kept: ::std::vec::Vec<_> = ::core::mem::take(&mut self.#field)
                            .into_iter()
                            .filter(|(key, _state)| !patched.contains_key(key))
                            .collect();
                        let fresh = patched
                            .into_iter()
                            .filter_map(|(key, slot)| ::core::option::Option::map(slot, |state| (key, state)));
                        self.#field = kept.into_iter().chain(fresh).collect();
                    }
                }
            })
        });
        Ok(quote! {
            #[derive(::core::clone::Clone, ::core::fmt::Debug, ::core::default::Default, ::core::cmp::PartialEq)]
            #visibility struct #patch {
                #(#declared,)*
            }

            impl ::machine::Patch for #name {
                type Patch = #patch;

                fn between(before: &#name, after: &#name) -> #patch {
                    #patch { #(#between,)* }
                }

                fn act(&mut self, patch: #patch) {
                    #(#acted)*
                }
            }
        })
    }
}
