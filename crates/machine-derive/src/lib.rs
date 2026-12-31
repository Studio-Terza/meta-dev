mod asking;
mod request;
mod state;

use asking::Asking;
use proc_macro::TokenStream;
use quote::ToTokens;
use request::Request;
use state::Next;
use syn::parse_macro_input;

#[proc_macro_derive(Asking, attributes(asks))]
pub fn derive_asking(input: TokenStream) -> TokenStream {
    let asking = parse_macro_input!(input as Asking);
    asking.into_token_stream().into()
}

#[proc_macro_derive(Next)]
pub fn derive_next(input: TokenStream) -> TokenStream {
    let next = parse_macro_input!(input as Next);
    next.into_token_stream().into()
}

#[proc_macro_derive(Request, attributes(request))]
pub fn derive_request(input: TokenStream) -> TokenStream {
    let request = parse_macro_input!(input as Request);
    request.into_token_stream().into()
}
