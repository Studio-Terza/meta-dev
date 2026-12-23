use expand::Derive;
use proc_macro::TokenStream;

#[proc_macro_derive(Built, attributes(built))]
pub fn derive_built(input: TokenStream) -> TokenStream {
    Derive::Built.derived(&input.into()).into()
}
