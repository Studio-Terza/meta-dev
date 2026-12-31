mod ask;
mod named;
mod protocol;
mod real;

use ask::Ask;
use expand::derived;
use named::{Op, Resource};
use proc_macro::TokenStream;
use protocol::Protocol;
use real::Real;

#[proc_macro_derive(Resource)]
pub fn derive_resource(input: TokenStream) -> TokenStream {
    derived!(Resource, input)
}

#[proc_macro_derive(Real)]
pub fn derive_real(input: TokenStream) -> TokenStream {
    derived!(Real, input)
}

#[proc_macro_derive(Protocol, attributes(protocol))]
pub fn derive_protocol(input: TokenStream) -> TokenStream {
    derived!(Protocol, input)
}

#[proc_macro_derive(Op)]
pub fn derive_op(input: TokenStream) -> TokenStream {
    derived!(Op, input)
}

#[proc_macro_derive(Ask, attributes(ask))]
pub fn derive_ask(input: TokenStream) -> TokenStream {
    derived!(Ask, input)
}
