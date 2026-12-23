use quote::quote;

use crate::expansion::Expansion;
use crate::item::Item;
use crate::refused::Refused;
use crate::written::Written;

#[derive(Debug)]
pub(crate) struct Parsed;

#[derive(Debug)]
pub(crate) struct Spelled;

impl Expansion for Parsed {
    fn expansion(item: Item) -> Result<Written, Refused> {
        let Item { own, generic, .. } = item;
        let deserialize = quote!(::serde::Deserialize<'newtype>);
        let body = quote! {
            fn deserialize<Arriving: ::serde::Deserializer<'newtype>>(
                arriving: Arriving,
            ) -> ::core::result::Result<Self, Arriving::Error> {
                let text = <::std::string::String as #deserialize>::deserialize(arriving)?;
                <Self as ::core::str::FromStr>::from_str(&text).map_err(::serde::de::Error::custom)
            }
        };
        Ok(generic.lent().implemented(&quote!(#deserialize for #own), &body))
    }
}

impl Expansion for Spelled {
    fn expansion(item: Item) -> Result<Written, Refused> {
        let Item { own, generic, .. } = item;
        let stored = quote!(::newtype::Spelled);
        Ok(generic.implemented(&quote!(::newtype::Stored for #own), &quote!(type Kind = #stored;)))
    }
}
