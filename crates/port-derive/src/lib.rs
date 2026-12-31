mod ask;
mod marked;
mod named;

use ask::Ask;
use marked::{Protocol, Real};
use named::{Op, Resource};
use proc_macro::TokenStream;
use quote::ToTokens;
use syn::parse_macro_input;

#[proc_macro_derive(Resource)]
pub fn derive_resource(input: TokenStream) -> TokenStream {
    let resource = parse_macro_input!(input as Resource);
    resource.into_token_stream().into()
}

#[proc_macro_derive(Real)]
pub fn derive_real(input: TokenStream) -> TokenStream {
    let real = parse_macro_input!(input as Real);
    real.into_token_stream().into()
}

#[proc_macro_derive(Protocol)]
pub fn derive_protocol(input: TokenStream) -> TokenStream {
    let protocol = parse_macro_input!(input as Protocol);
    protocol.into_token_stream().into()
}

#[proc_macro_derive(Op)]
pub fn derive_op(input: TokenStream) -> TokenStream {
    let op = parse_macro_input!(input as Op);
    op.into_token_stream().into()
}

#[proc_macro_derive(Ask, attributes(ask))]
pub fn derive_ask(input: TokenStream) -> TokenStream {
    let ask = parse_macro_input!(input as Ask);
    ask.into_token_stream().into()
}
