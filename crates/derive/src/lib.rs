use expand::edge::Edge;
use expand::machine::Keyed;
use expand::newtype::{
    CheckedDeserializing, Constructors, Deserializing, Formatting, Generating, Parsed, Serializing, Spelled,
};
use expand::patch::Patch;
use expand::port::{Ask, Op, Protocol, Real, Request, Resource};
use expand::provenance::{Foreign, Ours};
use expand::state::Next;
use expand::step::Step;
use expand::store::{Columns, Statement};
use expand::tree::Embedded;
use expand::{Expansion, Input};
use file_ports::{Disk, Files, Location};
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

#[proc_macro_derive(Next)]
pub fn derive_next(input: TokenStream) -> TokenStream {
    Input::<Next>::derived(input.into()).into()
}

#[proc_macro_derive(Ours)]
pub fn derive_ours(input: TokenStream) -> TokenStream {
    Input::<Ours>::derived(input.into()).into()
}

#[proc_macro_derive(Foreign)]
pub fn derive_foreign(input: TokenStream) -> TokenStream {
    Input::<Foreign>::derived(input.into()).into()
}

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

#[proc_macro_derive(Request, attributes(request))]
pub fn derive_request(input: TokenStream) -> TokenStream {
    Input::<Request>::derived(input.into()).into()
}

#[proc_macro_derive(Op)]
pub fn derive_op(input: TokenStream) -> TokenStream {
    Input::<Op>::derived(input.into()).into()
}

#[proc_macro_derive(Ask, attributes(ask))]
pub fn derive_ask(input: TokenStream) -> TokenStream {
    Input::<Ask>::derived(input.into()).into()
}

#[proc_macro_derive(Newtype, attributes(newtype))]
pub fn derive_newtype(input: TokenStream) -> TokenStream {
    Input::<Constructors>::derived(input.into()).into()
}

#[proc_macro_derive(Arbitrary, attributes(newtype))]
pub fn derive_arbitrary(input: TokenStream) -> TokenStream {
    Input::<Generating>::derived(input.into()).into()
}

#[proc_macro_derive(Display, attributes(newtype))]
pub fn derive_display(input: TokenStream) -> TokenStream {
    Input::<Formatting>::derived(input.into()).into()
}

#[proc_macro_derive(Deserialize, attributes(newtype))]
pub fn derive_deserialize(input: TokenStream) -> TokenStream {
    Input::<Deserializing>::derived(input.into()).into()
}

#[proc_macro_derive(CheckedDeserialize, attributes(newtype))]
pub fn derive_checked_deserialize(input: TokenStream) -> TokenStream {
    Input::<CheckedDeserializing>::derived(input.into()).into()
}

#[proc_macro_derive(Serialize, attributes(newtype))]
pub fn derive_serialize(input: TokenStream) -> TokenStream {
    Input::<Serializing>::derived(input.into()).into()
}

#[proc_macro_derive(Parsed)]
pub fn derive_parsed(input: TokenStream) -> TokenStream {
    Input::<Parsed>::derived(input.into()).into()
}

#[proc_macro_derive(Spelled)]
pub fn derive_spelled(input: TokenStream) -> TokenStream {
    Input::<Spelled>::derived(input.into()).into()
}

#[proc_macro_derive(Statement, attributes(statement))]
pub fn derive_statement(input: TokenStream) -> TokenStream {
    Statement::read(input.into(), |path| Disk.read_text(path)).into()
}

#[proc_macro_derive(Embedded, attributes(embedded))]
pub fn derive_embedded(input: TokenStream) -> TokenStream {
    let calling = input.clone().into_iter().next().and_then(|named| named.span().local_file()).map(Location::from);
    let base = calling.and_then(|file| file.parent()).unwrap_or_default();
    Embedded::read(input.into(), &Disk, &base).into()
}

#[proc_macro_derive(Columns)]
pub fn derive_columns(input: TokenStream) -> TokenStream {
    Columns::derived(input.into()).into()
}
