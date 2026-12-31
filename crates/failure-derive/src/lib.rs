mod tree;

use proc_macro::TokenStream;
use quote::ToTokens;
use syn::parse_macro_input;
use tree::Embedded;

#[proc_macro_derive(Embedded, attributes(embedded))]
pub fn derive_embedded(input: TokenStream) -> TokenStream {
    let embedded = parse_macro_input!(input as Embedded);
    embedded.into_token_stream().into()
}
