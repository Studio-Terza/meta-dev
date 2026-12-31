mod generated;
mod parsed;
mod settings;
mod wrapped;

use expand::derived;
use generated::Generating;
use parsed::Parsed;
use proc_macro::TokenStream;
use wrapped::{Constructors, Deserializing, Formatting, Serializing};

#[proc_macro_derive(Newtype, attributes(newtype))]
pub fn derive_newtype(input: TokenStream) -> TokenStream {
    derived!(Constructors, input)
}

#[proc_macro_derive(Arbitrary, attributes(newtype))]
pub fn derive_arbitrary(input: TokenStream) -> TokenStream {
    derived!(Generating, input)
}

#[proc_macro_derive(Display, attributes(newtype))]
pub fn derive_display(input: TokenStream) -> TokenStream {
    derived!(Formatting, input)
}

#[proc_macro_derive(Deserialize, attributes(newtype))]
pub fn derive_deserialize(input: TokenStream) -> TokenStream {
    derived!(Deserializing, input)
}

#[proc_macro_derive(Serialize, attributes(newtype))]
pub fn derive_serialize(input: TokenStream) -> TokenStream {
    derived!(Serializing, input)
}

#[proc_macro_derive(Parsed)]
pub fn derive_parsed(input: TokenStream) -> TokenStream {
    derived!(Parsed, input)
}
