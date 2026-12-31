mod provenance;
mod shaped;

use proc_macro::TokenStream;
use provenance::{Foreign, Ours};
use quote::ToTokens;
use shaped::Shaped;
use syn::parse_macro_input;

#[proc_macro_derive(Ours)]
pub fn derive_ours(input: TokenStream) -> TokenStream {
    let ours = parse_macro_input!(input as Ours);
    ours.into_token_stream().into()
}

#[proc_macro_derive(Foreign)]
pub fn derive_foreign(input: TokenStream) -> TokenStream {
    let foreign = parse_macro_input!(input as Foreign);
    foreign.into_token_stream().into()
}

#[proc_macro_derive(Shaped)]
pub fn derive_shaped(input: TokenStream) -> TokenStream {
    let shaped = parse_macro_input!(input as Shaped);
    shaped.into_token_stream().into()
}
