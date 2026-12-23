use proc_macro2::{Span, TokenStream};
use quote::quote;
use syn::punctuated::Punctuated;
use syn::{Data, DataStruct, DeriveInput, Fields, Generics, Ident, LitStr, Type};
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
    held: Option<Ident>,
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
        let DeriveInput { ident, generics, data, .. } = input;
        let fields = match data {
            Data::Struct(DataStruct { fields: Fields::Unnamed(fields), .. }) => fields.unnamed,
            Data::Struct(_) | Data::Enum(_) | Data::Union(_) => Punctuated::new(),
        };
        let mut parameters = generics.type_params().map(|parameter| &parameter.ident);
        let held = parameters.find(|parameter| {
            fields.iter().any(|field| matches!(&field.ty, Type::Path(typed) if typed.path.is_ident(*parameter)))
        });
        Named { held: held.cloned(), ident, generics }
    }
}

impl Expansion for Op {
    fn expansion(input: DeriveInput) -> syn::Result<TokenStream> {
        Ok(Named::from(input).implementing(Derived::Op))
    }
}

impl Expansion for Resource {
    fn expansion(input: DeriveInput) -> syn::Result<TokenStream> {
        Ok(Named { held: None, ..Named::from(input) }.implementing(Derived::Resource))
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
        let own = quote!(::port_core::OpName::new(concat!(module_path!(), #path)));
        let named = self.held.as_ref().map_or(own, |held| quote!(<#held as ::port_core::Op>::#declared));
        quote! { const #declared: ::port_core::OpName = #named; }
    }
}
