use proc_macro2::TokenStream;
use syn::{DeriveInput, Result, parse2};

pub trait Expansion {
    fn expansion(input: DeriveInput) -> Result<TokenStream>;

    #[must_use]
    fn derived(tokens: TokenStream) -> TokenStream {
        match parse2::<DeriveInput>(tokens).and_then(Self::expansion) {
            Ok(expansion) => expansion,
            Err(error) => error.to_compile_error(),
        }
    }
}
