use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::punctuated::Punctuated;
use syn::{
    Data, DeriveInput, Error, Expr, ExprLit, Field, GenericArgument, Ident, Lit, LitStr, MetaNameValue, PathArguments,
    Token, Type,
};

use crate::Expansion;

#[derive(Debug)]
pub struct Keyed;

#[derive(strum::Display, Clone, Copy, Debug)]
#[strum(serialize_all = "lowercase")]
enum Setting {
    Tag,
    List,
}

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

    fn maps(input: &DeriveInput) -> syn::Result<Vec<Map<'_>>> {
        let Data::Struct(shape) = &input.data else {
            return Err(Error::new_spanned(&input.ident, "Keyed derives on a struct of BTreeMaps, one per state"));
        };
        shape.fields.iter().enumerate().map(|(at, field)| Keyed::map(at, field)).collect()
    }

    fn map(at: usize, field: &Field) -> syn::Result<Map<'_>> {
        let named = field.ident.as_ref().ok_or_else(|| Error::new_spanned(field, "Keyed maps are named fields"))?;
        let tag = Keyed::named(&field.attrs, Setting::Tag)?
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

    fn named(attributes: &[syn::Attribute], setting: Setting) -> syn::Result<Option<LitStr>> {
        let wanted = setting.to_string();
        let marked = attributes.iter().filter(|attribute| attribute.path().is_ident(Keyed::ATTRIBUTE));
        let pairs = marked
            .map(|attribute| attribute.parse_args_with(Punctuated::<MetaNameValue, Token![,]>::parse_terminated))
            .collect::<syn::Result<Vec<_>>>()?;
        Ok(pairs.into_iter().flatten().filter(|pair| pair.path.is_ident(&wanted)).find_map(|pair| match pair.value {
            Expr::Lit(ExprLit { lit: Lit::Str(spelled), .. }) => Some(spelled),
            _ => None,
        }))
    }
}

impl Expansion for Keyed {
    fn expansion(input: DeriveInput) -> syn::Result<TokenStream> {
        let name = &input.ident;
        let list = Keyed::named(&input.attrs, Setting::List)?
            .ok_or_else(|| Error::new_spanned(name, "a Keyed collection names its list: #[keyed(list = \"...\")]"))?;
        let maps = Keyed::maps(&input)?;
        let held = maps.iter().map(|Map { field, key, state, .. }| {
            quote! {
                impl ::machine::Keyed<#state, #key> for #name {
                    fn placed(self, key: #key, state: #state) -> #name {
                        #name { #field: self.#field.into_iter().chain([(key, state)]).collect(), ..self }
                    }

                    fn moved<Input>(self, key: #key, input: Input) -> #name
                    where
                        #state: ::machine::Edge<Input>,
                        #name: ::machine::Keyed<<#state as ::machine::Edge<Input>>::Next, #key>,
                    {
                        let mut #field = self.#field;
                        let held = #field.remove(&key);
                        let rest = #name { #field, ..self };
                        match held {
                            ::core::option::Option::Some(state) => {
                                ::machine::Keyed::placed(rest, key, ::machine::Edge::take(state, input))
                            }
                            ::core::option::Option::None => rest,
                        }
                    }
                }
            }
        });
        let variants =
            maps.iter().map(|Map { variant, tag, state, .. }| quote!(#[serde(rename = #tag)] #variant(#state)));
        let listed =
            maps.iter().map(|Map { field, variant, .. }| quote!(self.#field.values().cloned().map(Entry::#variant)));
        let entered = maps
            .iter()
            .map(|Map { variant, .. }| quote!(Entry::#variant(state) => ::machine::Enters::entered(state, held)));
        Ok(quote! {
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
                        let empty = Filled(<#name as ::core::default::Default>::default());
                        ::core::result::Result::Ok(::pipeline::Walk::stepped(empty, listed.entries).0)
                    }
                }

                struct Filled(#name);

                impl ::pipeline::Stepping for Filled {
                    type Item = Entry;

                    fn stepped(self, entry: Entry) -> Filled {
                        let Filled(held) = self;
                        Filled(match entry {
                            #(#entered,)*
                        })
                    }
                }
            };
        })
    }
}
