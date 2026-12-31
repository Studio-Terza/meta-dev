mod cache;
mod columns;
mod query;
mod spelled;
mod storing;

use columns::Columns;
use expand::derived;
use proc_macro::TokenStream;
use query::Statement;
use spelled::Spelled;
use storing::Storing;

#[proc_macro_derive(Statement, attributes(statement))]
pub fn derive_statement(input: TokenStream) -> TokenStream {
    derived!(Statement, input)
}

#[proc_macro_derive(Columns)]
pub fn derive_columns(input: TokenStream) -> TokenStream {
    derived!(Columns, input)
}

#[proc_macro_derive(Column)]
pub fn derive_column(input: TokenStream) -> TokenStream {
    derived!(Storing, input)
}

#[proc_macro_derive(Spelled)]
pub fn derive_spelled(input: TokenStream) -> TokenStream {
    derived!(Spelled, input)
}
