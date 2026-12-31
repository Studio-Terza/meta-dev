#[proc_macro_derive(Shown)]
pub fn derive_shown(input: TokenStream) -> TokenStream { input }

#[proc_macro_attribute]
pub fn checked(_: TokenStream, item: TokenStream) -> TokenStream { item }

#[proc_macro]
pub fn listed(input: TokenStream) -> TokenStream { input }

#[macro_export]
macro_rules! exported { () => {}; }

pub struct Held;

impl Held {
    pub fn local() {
        macro_rules! inner { () => {}; }
        inner!();
        exported!();
    }
}
