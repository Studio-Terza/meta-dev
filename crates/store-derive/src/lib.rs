mod cache;
mod columns;
mod spelled;
mod statement;
mod storing;

use columns::Columns;
use proc_macro::TokenStream;
use quote::ToTokens;
use spelled::Spelled;
use statement::Statement;
use storing::Storing;
use syn::parse_macro_input;

#[proc_macro_derive(Statement, attributes(statement))]
pub fn derive_statement(input: TokenStream) -> TokenStream {
    let statement = parse_macro_input!(input as Statement);
    statement.into_token_stream().into()
}

#[proc_macro_derive(Columns)]
pub fn derive_columns(input: TokenStream) -> TokenStream {
    let columns = parse_macro_input!(input as Columns);
    columns.into_token_stream().into()
}

#[proc_macro_derive(Column)]
pub fn derive_column(input: TokenStream) -> TokenStream {
    let storing = parse_macro_input!(input as Storing);
    storing.into_token_stream().into()
}

#[proc_macro_derive(Spelled)]
pub fn derive_spelled(input: TokenStream) -> TokenStream {
    let spelled = parse_macro_input!(input as Spelled);
    spelled.into_token_stream().into()
}
