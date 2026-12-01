mod inner;
pub use inner::{Field, Hidden, Refusal, Unused, Used, Variant};

pub struct Rooted;

#[proc_macro_derive(Used)]
pub fn derive_used(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    input
}
