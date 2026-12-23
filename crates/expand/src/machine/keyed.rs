use quote::{format_ident, quote};

use crate::expansion::Expansion;
use crate::item::{Field, Fields, Item, Shape};
use crate::marks::{Marker, Settings, Worded};
use crate::named::Named;
use crate::refused::Refused;
use crate::typed::{Mapped, Typed};
use crate::written::Written;

#[derive(Debug)]
pub(crate) struct Keyed;

#[derive(strum::Display, strum::VariantArray, Clone, Copy, Debug, PartialEq, Eq)]
#[strum(serialize_all = "lowercase")]
enum Setting {
    List,
    Tag,
}

#[derive(Debug)]
struct Map {
    field: Named,
    tag: Worded,
    key: Typed,
    state: Typed,
}

#[derive(Debug, thiserror::Error)]
enum Refusal {
    #[error("Keyed derives on a struct of BTreeMaps, one per state")]
    Unmapped,
    #[error("Keyed maps are named fields")]
    Unnamed,
    #[error("each Keyed map names its tag: #[keyed(tag = \"...\")]")]
    Untagged,
    #[error("a Keyed collection names its list: #[keyed(list = \"...\")]")]
    Unlisted,
}

impl TryFrom<&Field> for Map {
    type Error = Refused;

    fn try_from(field: &Field) -> Result<Map, Refused> {
        let settings: Settings<Setting> = field.marks.read(Marker::Keyed)?;
        let tag = settings.valued(Setting::Tag)?.ok_or_else(|| Refused::at(&field.name, Refusal::Untagged))?;
        let Mapped { key, state } = Mapped::try_from(&field.held)?;
        Ok(Map { field: field.name.clone(), tag, key, state })
    }
}

impl Expansion for Keyed {
    fn expansion(item: Item) -> Result<Written, Refused> {
        let Item { name, marks, shape, .. } = item;
        let settings: Settings<Setting> = marks.read(Marker::Keyed)?;
        let list: Worded = settings.valued(Setting::List)?.ok_or_else(|| Refused::at(&name, Refusal::Unlisted))?;
        let fields = match shape {
            Shape::Struct(Fields::Named(fields)) => Ok(fields),
            Shape::Struct(Fields::Unnamed(_)) => Err(Refused::at(&name, Refusal::Unnamed)),
            Shape::Enum(_) | Shape::Union(_) => Err(Refused::at(&name, Refusal::Unmapped)),
        }?;
        let maps: Vec<Map> = fields.iter().map(Map::try_from).collect::<Result<_, _>>()?;
        let variants: Vec<Named> = (0..maps.len()).map(|at| Named::from(format_ident!("Held{at}"))).collect();
        let named: Vec<&Named> = maps.iter().map(|map| &map.field).collect();
        let tags = maps.iter().map(|map| &map.tag);
        let keys: Vec<&Typed> = maps.iter().map(|map| &map.key).collect();
        let states: Vec<&Typed> = maps.iter().map(|map| &map.state).collect();
        let expansion = quote! {
            #(
                impl ::machine::Keyed<#states, #keys> for #name {
                    fn taken(&mut self, key: &#keys) -> ::core::option::Option<#states> {
                        self.#named.remove(key)
                    }

                    fn placed(&mut self, key: #keys, state: #states) -> #keys {
                        let kept: ::std::vec::Vec<_> = ::core::mem::take(&mut self.#named)
                            .into_iter()
                            .filter(|(held, _state)| *held != key)
                            .collect();
                        let placed = (::core::clone::Clone::clone(&key), state);
                        self.#named = kept.into_iter().chain([placed]).collect();
                        key
                    }
                }
            )*

            const _: () = {
                #[derive(::serde::Serialize, ::serde::Deserialize)]
                enum Entry {
                    #(#[serde(rename = #tags)] #variants(#states),)*
                }

                #[derive(::serde::Serialize, ::serde::Deserialize)]
                struct Listed {
                    #[serde(default, rename = #list, skip_serializing_if = "Vec::is_empty")]
                    entries: ::std::vec::Vec<Entry>,
                }

                impl ::serde::Serialize for #name {
                    fn serialize<Writing: ::serde::Serializer>(&self, writing: Writing) -> ::core::result::Result<Writing::Ok, Writing::Error> {
                        let entries = ::core::iter::empty() #(.chain(self.#named.values().cloned().map(Entry::#variants)))* .collect();
                        ::serde::Serialize::serialize(&Listed { entries }, writing)
                    }
                }

                impl<'arriving> ::serde::Deserialize<'arriving> for #name {
                    fn deserialize<Reading: ::serde::Deserializer<'arriving>>(reading: Reading) -> ::core::result::Result<#name, Reading::Error> {
                        let listed = <Listed as ::serde::Deserialize>::deserialize(reading)?;
                        let mut collection = #name { #(#named: ::std::collections::BTreeMap::new(),)* };
                        let _filed: () = listed.entries.into_iter().map(|entry| match entry {
                            #(
                                Entry::#variants(held) => {
                                    let key = <#keys as ::core::convert::From<&_>>::from(&held);
                                    let _placed = ::machine::Keyed::<#states, _>::placed(&mut collection, key, held);
                                }
                            )*
                        }).collect();
                        ::core::result::Result::Ok(collection)
                    }
                }
            };
        };
        Ok(expansion.into())
    }
}
