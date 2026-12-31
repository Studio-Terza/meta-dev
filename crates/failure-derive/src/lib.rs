mod tree;

use expand::derived;
use proc_macro::TokenStream;
use tree::Embedded;

#[proc_macro_derive(Embedded, attributes(embedded))]
pub fn derive_embedded(input: TokenStream) -> TokenStream {
    derived!(Embedded, input)
}
