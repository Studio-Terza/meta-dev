use expand::Derive;
use proc_macro::TokenStream;

#[proc_macro_derive(Ours)]
pub fn derive_ours(input: TokenStream) -> TokenStream {
    Derive::Ours.derived(&input.into()).into()
}

#[proc_macro_derive(Foreign)]
pub fn derive_foreign(input: TokenStream) -> TokenStream {
    Derive::Foreign.derived(&input.into()).into()
}
