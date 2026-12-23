use expand::{Derive, Embed};
use file_ports::{Disk, Location};
use proc_macro::TokenStream;

#[proc_macro_derive(Statement, attributes(statement))]
pub fn derive_statement(input: TokenStream) -> TokenStream {
    Embed::Statement.embedded(&input.into(), &Disk, &Location::default()).into()
}

#[proc_macro_derive(Schema, attributes(schema))]
pub fn derive_schema(input: TokenStream) -> TokenStream {
    let calling = input.clone().into_iter().next().and_then(|named| named.span().local_file()).map(Location::from);
    let base = calling.and_then(|file| file.parent()).unwrap_or_default();
    Embed::Schema.embedded(&input.into(), &Disk, &base).into()
}

#[proc_macro_derive(Columns)]
pub fn derive_columns(input: TokenStream) -> TokenStream {
    Derive::Columns.derived(&input.into()).into()
}
