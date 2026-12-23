use expand::Derive;
use proc_macro::TokenStream;

#[proc_macro_derive(Real)]
pub fn derive_real(input: TokenStream) -> TokenStream {
    Derive::Real.derived(&input.into()).into()
}

#[proc_macro_derive(Protocol, attributes(protocol))]
pub fn derive_protocol(input: TokenStream) -> TokenStream {
    Derive::Protocol.derived(&input.into()).into()
}

#[proc_macro_derive(Ask, attributes(ask))]
pub fn derive_ask(input: TokenStream) -> TokenStream {
    Derive::Ask.derived(&input.into()).into()
}
