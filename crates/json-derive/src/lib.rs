use expand::Expansion;
use expand::provenance::{Foreign, Ours};
use expand::shaped::Shaped;
use proc_macro::TokenStream;

#[proc_macro_derive(Ours)]
pub fn derive_ours(input: TokenStream) -> TokenStream {
    Ours::derived(input.into()).into()
}

#[proc_macro_derive(Foreign)]
pub fn derive_foreign(input: TokenStream) -> TokenStream {
    Foreign::derived(input.into()).into()
}

#[proc_macro_derive(Shaped)]
pub fn derive_shaped(input: TokenStream) -> TokenStream {
    Shaped::derived(input.into()).into()
}
