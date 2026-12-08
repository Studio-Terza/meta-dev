use proc_macro::TokenStream;

#[proc_macro_derive(Shown, attributes(shown))]
pub fn derive_shown(input: TokenStream) -> TokenStream {
    input
}

#[proc_macro_attribute]
pub fn steps(_: TokenStream, item: TokenStream) -> TokenStream {
    item
}

#[proc_macro]
pub fn listed(input: TokenStream) -> TokenStream {
    input
}

macro_rules! defined {
    () => {
        #[proc_macro]
        pub fn hidden(input: TokenStream) -> TokenStream {
            input
        }
    };
}
