use expand::Expansion;
use expand::store::{Columns, Statement};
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
