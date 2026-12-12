use expand::provenance::{Foreign, Ours};
use expand::{Expansion, Input};
use proc_macro::TokenStream;

#[proc_macro_derive(Ours)]
pub fn derive_ours(input: TokenStream) -> TokenStream {
    Input::<Ours>::derived(input.into()).into()
}

#[proc_macro_derive(Foreign)]
pub fn derive_foreign(input: TokenStream) -> TokenStream {
    Input::<Foreign>::derived(input.into()).into()
}
