use proc_macro2::TokenStream;
use syn::DeriveInput;

pub trait Expansion {
    fn expansion(input: DeriveInput) -> syn::Result<TokenStream>;

    #[must_use]
    fn derived(tokens: TokenStream) -> TokenStream {
        match syn::parse2::<DeriveInput>(tokens).and_then(Self::expansion) {
            Ok(expansion) => expansion,
            Err(error) => error.to_compile_error(),
        }
    }
}
