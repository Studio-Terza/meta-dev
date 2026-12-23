use expand::Derive;
use proc_macro::TokenStream;

#[proc_macro_derive(Newtype, attributes(newtype))]
pub fn derive_newtype(input: TokenStream) -> TokenStream {
    Derive::Constructors.derived(&input.into()).into()
}

#[proc_macro_derive(Arbitrary, attributes(newtype))]
pub fn derive_arbitrary(input: TokenStream) -> TokenStream {
    Derive::Generating.derived(&input.into()).into()
}

#[proc_macro_derive(Display, attributes(newtype))]
pub fn derive_display(input: TokenStream) -> TokenStream {
    Derive::Formatting.derived(&input.into()).into()
}

#[proc_macro_derive(Deserialize, attributes(newtype))]
pub fn derive_deserialize(input: TokenStream) -> TokenStream {
    Derive::Deserializing.derived(&input.into()).into()
}

#[proc_macro_derive(CheckedDeserialize, attributes(newtype))]
pub fn derive_checked_deserialize(input: TokenStream) -> TokenStream {
    Derive::CheckedDeserializing.derived(&input.into()).into()
}

#[proc_macro_derive(Serialize, attributes(newtype))]
pub fn derive_serialize(input: TokenStream) -> TokenStream {
    Derive::Serializing.derived(&input.into()).into()
}

#[proc_macro_derive(Measure, attributes(measure))]
pub fn derive_measure(input: TokenStream) -> TokenStream {
    Derive::Measured.derived(&input.into()).into()
}

#[proc_macro_derive(Parsed)]
pub fn derive_parsed(input: TokenStream) -> TokenStream {
    Derive::Parsed.derived(&input.into()).into()
}

#[proc_macro_derive(Spelled)]
pub fn derive_spelled(input: TokenStream) -> TokenStream {
    Derive::Spelled.derived(&input.into()).into()
}
