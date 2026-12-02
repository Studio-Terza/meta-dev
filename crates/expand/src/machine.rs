use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::punctuated::Punctuated;
use syn::{
    Data, DeriveInput, Error, Expr, ExprLit, Field, GenericArgument, Ident, Lit, LitStr, MetaNameValue, PathArguments,
    Token, Type,
};

use crate::{Expansion, Input};

#[derive(Debug)]
pub struct Keyed;

#[derive(Debug)]
struct Map<'input> {
    field: &'input Ident,
    variant: Ident,
    tag: LitStr,
    key: &'input Type,
    state: &'input Type,
}

impl Keyed {
    const ATTRIBUTE: &'static str = "keyed";
    const TAG: &'static str = "tag";
    const LIST: &'static str = "list";

    fn maps(input: &DeriveInput) -> syn::Result<Vec<Map<'_>>> {
        let Data::Struct(shape) = &input.data else {
            return Err(Error::new_spanned(&input.ident, "Keyed derives on a struct of BTreeMaps, one per state"));
        };
        shape.fields.iter().enumerate().map(|(at, field)| Keyed::map(at, field)).collect()
    }

    fn map(at: usize, field: &Field) -> syn::Result<Map<'_>> {
        let named = field.ident.as_ref().ok_or_else(|| Error::new_spanned(field, "Keyed maps are named fields"))?;
        let tag = Keyed::named(&field.attrs, Keyed::TAG)?
            .ok_or_else(|| Error::new_spanned(named, "each Keyed map names its tag: #[keyed(tag = \"...\")]"))?;
        let unmapped = || Error::new_spanned(&field.ty, "a Keyed field is a BTreeMap<Key, State>");
        let arguments = Keyed::arguments(&field.ty).ok_or_else(unmapped)?;
        match arguments.as_slice() {
            [key, state] => Ok(Map { field: named, variant: format_ident!("Held{at}"), tag, key, state }),
            _ => Err(unmapped()),
        }
    }

    fn arguments(written: &Type) -> Option<Vec<&Type>> {
        let Type::Path(path) = written else { return None };
        let PathArguments::AngleBracketed(angled) = &path.path.segments.last()?.arguments else { return None };
        let types = angled.args.iter().filter_map(|argument| match argument {
            GenericArgument::Type(argued) => Some(argued),
            _ => None,
        });
        Some(types.collect())
    }

    fn named(attributes: &[syn::Attribute], wanted: &str) -> syn::Result<Option<LitStr>> {
        let marked = attributes.iter().filter(|attribute| attribute.path().is_ident(Keyed::ATTRIBUTE));
        let pairs = marked
            .map(|attribute| attribute.parse_args_with(Punctuated::<MetaNameValue, Token![,]>::parse_terminated))
            .collect::<syn::Result<Vec<_>>>()?;
        Ok(pairs.into_iter().flatten().filter(|pair| pair.path.is_ident(wanted)).find_map(|pair| match pair.value {
            Expr::Lit(ExprLit { lit: Lit::Str(spelled), .. }) => Some(spelled),
            _ => None,
        }))
    }
}

impl Expansion for Input<Keyed> {
    fn expansion(self) -> syn::Result<TokenStream> {
        let input = self.into_inner();
        let name = &input.ident;
        let list = Keyed::named(&input.attrs, Keyed::LIST)?
            .ok_or_else(|| Error::new_spanned(name, "a Keyed collection names its list: #[keyed(list = \"...\")]"))?;
        let maps = Keyed::maps(&input)?;
        let held = maps.iter().map(|Map { field, key, state, .. }| {
            quote! {
                impl ::machine::Holds<#state, #key> for #name {
                    fn taken(&mut self, key: &#key) -> ::core::option::Option<#state> {
                        self.#field.remove(key)
                    }
                }

                impl ::machine::Place<#name, #key> for #state {
                    fn placed(self, collection: &mut #name, key: #key) -> #key {
                        collection.#field.insert(::core::clone::Clone::clone(&key), self);
                        key
                    }
                }
            }
        });
        let variants =
            maps.iter().map(|Map { variant, tag, state, .. }| quote!(#[serde(rename = #tag)] #variant(#state)));
        let listed =
            maps.iter().map(|Map { field, variant, .. }| quote!(self.#field.values().cloned().map(Entry::#variant)));
        let fields = maps.iter().map(|Map { field, .. }| quote!(#field: ::std::collections::BTreeMap::new()));
        let filed = maps.iter().map(|Map { field, variant, key, .. }| {
            quote!(Entry::#variant(state) => { collection.#field.insert(<#key as ::core::convert::From<&_>>::from(&state), state); })
        });
        Ok(quote! {
            impl ::machine::Keyed for #name {}

            #(#held)*

            const _: () = {
                #[derive(::serde::Serialize, ::serde::Deserialize)]
                enum Entry {
                    #(#variants,)*
                }

                #[derive(::serde::Serialize, ::serde::Deserialize)]
                struct Listed {
                    #[serde(default, rename = #list, skip_serializing_if = "Vec::is_empty")]
                    entries: ::std::vec::Vec<Entry>,
                }

                impl ::serde::Serialize for #name {
                    fn serialize<Writing: ::serde::Serializer>(&self, writing: Writing) -> ::core::result::Result<Writing::Ok, Writing::Error> {
                        let entries = ::core::iter::empty() #(.chain(#listed))* .collect();
                        ::serde::Serialize::serialize(&Listed { entries }, writing)
                    }
                }

                impl<'arriving> ::serde::Deserialize<'arriving> for #name {
                    fn deserialize<Reading: ::serde::Deserializer<'arriving>>(reading: Reading) -> ::core::result::Result<#name, Reading::Error> {
                        let listed = <Listed as ::serde::Deserialize>::deserialize(reading)?;
                        let mut collection = #name { #(#fields,)* };
                        for entry in listed.entries {
                            match entry {
                                #(#filed)*
                            }
                        }
                        ::core::result::Result::Ok(collection)
                    }
                }
            };
        })
    }
}
