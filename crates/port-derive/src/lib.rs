use expand::port::{Ask, Op, Protocol, Real, Resource};
use expand::{Expansion, Input};
use proc_macro::TokenStream;

#[proc_macro_derive(Resource)]
pub fn derive_resource(input: TokenStream) -> TokenStream {
    Input::<Resource>::derived(input.into()).into()
}

#[proc_macro_derive(Real)]
pub fn derive_real(input: TokenStream) -> TokenStream {
    Input::<Real>::derived(input.into()).into()
}

#[proc_macro_derive(Protocol, attributes(protocol))]
pub fn derive_protocol(input: TokenStream) -> TokenStream {
    Input::<Protocol>::derived(input.into()).into()
}

#[proc_macro_derive(Op)]
pub fn derive_op(input: TokenStream) -> TokenStream {
    Input::<Op>::derived(input.into()).into()
}

#[proc_macro_derive(Ask, attributes(ask))]
pub fn derive_ask(input: TokenStream) -> TokenStream {
    Input::<Ask>::derived(input.into()).into()
}
