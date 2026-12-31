mod newtype;
mod parsed;

use newtype::{Arbitrary, Deserialize, Display, Newtype, Serialize};
use parsed::Parsed;
use proc_macro::TokenStream;
use quote::ToTokens;
use syn::parse_macro_input;

#[proc_macro_derive(Newtype)]
pub fn derive_newtype(input: TokenStream) -> TokenStream {
    let newtype = parse_macro_input!(input as Newtype);
    newtype.into_token_stream().into()
}

#[proc_macro_derive(Arbitrary)]
pub fn derive_arbitrary(input: TokenStream) -> TokenStream {
    let arbitrary = parse_macro_input!(input as Arbitrary);
    arbitrary.into_token_stream().into()
}

#[proc_macro_derive(Display)]
pub fn derive_display(input: TokenStream) -> TokenStream {
    let display = parse_macro_input!(input as Display);
    display.into_token_stream().into()
}

#[proc_macro_derive(Deserialize)]
pub fn derive_deserialize(input: TokenStream) -> TokenStream {
    let deserialize = parse_macro_input!(input as Deserialize);
    deserialize.into_token_stream().into()
}

#[proc_macro_derive(Serialize)]
pub fn derive_serialize(input: TokenStream) -> TokenStream {
    let serialize = parse_macro_input!(input as Serialize);
    serialize.into_token_stream().into()
}

#[proc_macro_derive(Parsed)]
pub fn derive_parsed(input: TokenStream) -> TokenStream {
    let parsed = parse_macro_input!(input as Parsed);
    parsed.into_token_stream().into()
}
