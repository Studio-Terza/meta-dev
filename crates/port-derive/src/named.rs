use expand::Expansion;
use proc_macro2::TokenStream;
use quote::quote;
use syn::DeriveInput;

#[derive(Debug)]
pub struct Op;

#[derive(Debug)]
pub struct Resource;

impl Expansion for Op {
    fn expansion(input: DeriveInput) -> syn::Result<TokenStream> {
        let name = &input.ident;
        let named = format!("::{name}");
        let (implemented, arguments, bounds) = input.generics.split_for_impl();
        Ok(quote! {
            impl #implemented ::port_core::Op for #name #arguments #bounds {
                const NAME: &'static str = concat!(module_path!(), #named);
            }
        })
    }
}

impl Expansion for Resource {
    fn expansion(input: DeriveInput) -> syn::Result<TokenStream> {
        let name = &input.ident;
        let named = format!("::{name}");
        let released = format!("::{name}::release");
        let (implemented, arguments, bounds) = input.generics.split_for_impl();
        Ok(quote! {
            impl #implemented ::port_core::Resource for #name #arguments #bounds {
                const NAME: &'static str = concat!(module_path!(), #named);
                const RELEASE: &'static str = concat!(module_path!(), #released);
            }
        })
    }
}
