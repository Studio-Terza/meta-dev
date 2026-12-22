use expand::edge::Edge;
use expand::machine::Keyed;
use expand::patch::Patch;
use expand::port::Request;
use expand::state::Next;
use expand::step::Step;
use expand::{Expansion, Input};
use proc_macro::TokenStream;

#[proc_macro_derive(Edge, attributes(edge))]
pub fn derive_edge(input: TokenStream) -> TokenStream {
    Input::<Edge>::derived(input.into()).into()
}

#[proc_macro_derive(Keyed, attributes(keyed))]
pub fn derive_keyed(input: TokenStream) -> TokenStream {
    Input::<Keyed>::derived(input.into()).into()
}

#[proc_macro_derive(State, attributes(state, asks))]
pub fn derive_state(input: TokenStream) -> TokenStream {
    Input::<Step>::derived(input.into()).into()
}

#[proc_macro_derive(Patch)]
pub fn derive_patch(input: TokenStream) -> TokenStream {
    Input::<Patch>::derived(input.into()).into()
}

#[proc_macro_derive(Driven)]
pub fn derive_driven(input: TokenStream) -> TokenStream {
    Input::<Next>::derived(input.into()).into()
}

#[proc_macro_derive(Request, attributes(request))]
pub fn derive_request(input: TokenStream) -> TokenStream {
    Input::<Request>::derived(input.into()).into()
}
