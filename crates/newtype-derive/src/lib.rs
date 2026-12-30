use expand::Expansion;
use expand::newtype::{Constructors, Deserializing, Formatting, Generating, Parsed, Serializing};
use proc_macro::TokenStream;

#[proc_macro_derive(Newtype, attributes(newtype))]
pub fn derive_newtype(input: TokenStream) -> TokenStream {
    Constructors::derived(input.into()).into()
}

#[proc_macro_derive(Arbitrary, attributes(newtype))]
pub fn derive_arbitrary(input: TokenStream) -> TokenStream {
    Generating::derived(input.into()).into()
}

#[proc_macro_derive(Display, attributes(newtype))]
pub fn derive_display(input: TokenStream) -> TokenStream {
    Formatting::derived(input.into()).into()
}

#[proc_macro_derive(Deserialize, attributes(newtype))]
pub fn derive_deserialize(input: TokenStream) -> TokenStream {
    Deserializing::derived(input.into()).into()
}

#[proc_macro_derive(Serialize, attributes(newtype))]
pub fn derive_serialize(input: TokenStream) -> TokenStream {
    Serializing::derived(input.into()).into()
}

#[proc_macro_derive(Parsed)]
pub fn derive_parsed(input: TokenStream) -> TokenStream {
    Parsed::derived(input.into()).into()
}
