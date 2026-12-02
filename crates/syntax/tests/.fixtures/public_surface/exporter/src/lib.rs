mod inner;
pub use inner::{Field, Hidden, Late, Lonely, Probe, Refusal, Shown, Unused, Used, Variant};

pub struct Rooted;

pub trait Spelled = Clone;

#[proc_macro_derive(Used)]
pub fn derive_used(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    input
}
