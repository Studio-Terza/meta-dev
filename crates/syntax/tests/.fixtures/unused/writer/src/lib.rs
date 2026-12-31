use proc_macro::TokenStream;

macro_rules! quote {
    ($($tokens:tt)*) => {
        stringify!($($tokens)*)
    };
}

#[proc_macro_derive(Written)]
pub fn written(_: TokenStream) -> TokenStream {
    quote!(
        impl ::unused::Kept for Running {
            fn kept(&self) -> ::unused::Whole {
                ::unused::Whole::made().spared()
            }
        }
    )
    .parse()
    .unwrap_or_default()
}
