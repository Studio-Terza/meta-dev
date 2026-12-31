use proc_macro2::TokenStream;
use syn::DeriveInput;

pub trait Expansion {
    fn expansion(input: DeriveInput) -> syn::Result<TokenStream>;
}

#[macro_export]
macro_rules! derived {
    ($expansion:ident, $input:ident) => {
        match syn::parse::<syn::DeriveInput>($input).and_then(<$expansion as $crate::Expansion>::expansion) {
            Ok(expansion) => expansion.into(),
            Err(error) => error.into_compile_error().into(),
        }
    };
}
