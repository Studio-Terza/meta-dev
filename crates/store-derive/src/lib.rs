use expand::Expansion;
use expand::newtype::Storing;
use expand::store::{Columns, Spelled, Statement};
use file_ports::Disk;
use proc_macro::TokenStream;

#[proc_macro_derive(Statement, attributes(statement))]
pub fn derive_statement(input: TokenStream) -> TokenStream {
    Statement::read(input.into(), &Disk).into()
}

#[proc_macro_derive(Columns)]
pub fn derive_columns(input: TokenStream) -> TokenStream {
    Columns::derived(input.into()).into()
}

#[proc_macro_derive(Column, attributes(newtype))]
pub fn derive_column(input: TokenStream) -> TokenStream {
    Storing::derived(input.into()).into()
}

#[proc_macro_derive(Spelled)]
pub fn derive_spelled(input: TokenStream) -> TokenStream {
    Spelled::derived(input.into()).into()
}
