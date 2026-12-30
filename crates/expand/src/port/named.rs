use proc_macro2::{Span, TokenStream};
use quote::quote;
use syn::{DeriveInput, Generics, Ident, LitStr};
use variant_ports::Enumerated;

use crate::Expansion;

#[derive(strum::VariantArray, Clone, Copy, Debug)]
enum Constant {
    Name,
    Release,
}

#[derive(Clone, Copy, Debug)]
enum Derived {
    Op,
    Resource,
}

#[derive(Debug)]
pub struct Op;

#[derive(Debug)]
pub struct Resource;

#[derive(Debug)]
struct Named {
    ident: Ident,
    generics: Generics,
}

impl Constant {
    fn declared(self) -> Ident {
        match self {
            Constant::Name => Ident::new("NAME", Span::call_site()),
            Constant::Release => Ident::new("RELEASE", Span::call_site()),
        }
    }

    fn path(self, ident: &Ident) -> LitStr {
        match self {
            Constant::Name => LitStr::new(&format!("::{ident}"), ident.span()),
            Constant::Release => LitStr::new(&format!("::{ident}::release"), ident.span()),
        }
    }
}

impl Derived {
    const OP: [Constant; 1] = [Constant::Name];

    fn implemented(self) -> TokenStream {
        match self {
            Derived::Op => quote!(::port_core::Op),
            Derived::Resource => quote!(::port_core::Resource),
        }
    }

    fn constants(self) -> &'static [Constant] {
        match self {
            Derived::Op => &Self::OP,
            Derived::Resource => <Constant as Enumerated>::VARIANTS,
        }
    }
}

impl From<DeriveInput> for Named {
    fn from(input: DeriveInput) -> Named {
        let DeriveInput { ident, generics, .. } = input;
        Named { ident, generics }
    }
}

impl Expansion for Op {
    fn expansion(input: DeriveInput) -> syn::Result<TokenStream> {
        Ok(Named::from(input).implementing(Derived::Op))
    }
}

impl Expansion for Resource {
    fn expansion(input: DeriveInput) -> syn::Result<TokenStream> {
        Ok(Named::from(input).implementing(Derived::Resource))
    }
}

impl Named {
    fn implementing(&self, derived: Derived) -> TokenStream {
        let name = &self.ident;
        let (parameters, arguments, bounds) = self.generics.split_for_impl();
        let implemented = derived.implemented();
        let constants = derived.constants().iter().map(|constant| self.constant(*constant));
        quote! {
            impl #parameters #implemented for #name #arguments #bounds {
                #(#constants)*
            }
        }
    }

    fn constant(&self, constant: Constant) -> TokenStream {
        let declared = constant.declared();
        let path = constant.path(&self.ident);
        quote! { const #declared: &'static str = concat!(module_path!(), #path); }
    }
}
