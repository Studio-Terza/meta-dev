use expand::Derive;
use proc_macro::TokenStream;

#[proc_macro_derive(Edge, attributes(edge))]
pub fn derive_edge(input: TokenStream) -> TokenStream {
    Derive::Edge.derived(&input.into()).into()
}

#[proc_macro_derive(Keyed, attributes(keyed))]
pub fn derive_keyed(input: TokenStream) -> TokenStream {
    Derive::Keyed.derived(&input.into()).into()
}

#[proc_macro_derive(State, attributes(state, asks))]
pub fn derive_state(input: TokenStream) -> TokenStream {
    Derive::Step.derived(&input.into()).into()
}

#[proc_macro_derive(Patch)]
pub fn derive_patch(input: TokenStream) -> TokenStream {
    Derive::Patch.derived(&input.into()).into()
}

#[proc_macro_derive(Driven)]
pub fn derive_driven(input: TokenStream) -> TokenStream {
    Derive::Next.derived(&input.into()).into()
}

#[proc_macro_derive(Request, attributes(request))]
pub fn derive_request(input: TokenStream) -> TokenStream {
    Derive::Request.derived(&input.into()).into()
}
