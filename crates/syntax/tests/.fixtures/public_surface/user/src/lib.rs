use exporter::{Late, Shown, Used, Worn};

struct Derived;

impl Derived {
    pub fn expansion() -> proc_macro2::TokenStream {
        quote::quote!(
            impl Derived { fn rooted() -> ::exporter::Rooted { ::exporter::Rooted } }
            ; ; exporter . . Unused , : exporter : , Lonely
        )
    }
}
