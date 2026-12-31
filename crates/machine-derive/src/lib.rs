mod asking;
mod request;
mod state;

use asking::Asking;
use expand::derived;
use proc_macro::TokenStream;
use request::Request;
use state::Next;

#[proc_macro_derive(Asking, attributes(asks))]
pub fn derive_asking(input: TokenStream) -> TokenStream {
    derived!(Asking, input)
}

#[proc_macro_derive(Next)]
pub fn derive_next(input: TokenStream) -> TokenStream {
    derived!(Next, input)
}

#[proc_macro_derive(Request, attributes(request))]
pub fn derive_request(input: TokenStream) -> TokenStream {
    derived!(Request, input)
}
