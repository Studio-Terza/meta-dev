use expand::Expansion;
use expand::port::{Ask, Protocol, Real};
use proc_macro::TokenStream;

#[proc_macro_derive(Real)]
pub fn derive_real(input: TokenStream) -> TokenStream {
    Real::derived(input.into()).into()
}

#[proc_macro_derive(Protocol, attributes(protocol))]
pub fn derive_protocol(input: TokenStream) -> TokenStream {
    Protocol::derived(input.into()).into()
}

#[proc_macro_derive(Ask, attributes(ask))]
pub fn derive_ask(input: TokenStream) -> TokenStream {
    Ask::derived(input.into()).into()
}
