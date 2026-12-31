mod provenance;
mod shaped;

use expand::derived;
use proc_macro::TokenStream;
use provenance::{Foreign, Ours};
use shaped::Shaped;

#[proc_macro_derive(Ours)]
pub fn derive_ours(input: TokenStream) -> TokenStream {
    derived!(Ours, input)
}

#[proc_macro_derive(Foreign)]
pub fn derive_foreign(input: TokenStream) -> TokenStream {
    derived!(Foreign, input)
}

#[proc_macro_derive(Shaped)]
pub fn derive_shaped(input: TokenStream) -> TokenStream {
    derived!(Shaped, input)
}
