use proc_macro2::TokenStream;
use quote::quote;
use syn::{Error, Field, Ident, Type};

#[derive(Debug)]
pub struct Bound {
    name: Ident,
    column: Type,
}

impl Bound {
    const UNNAMED: &'static str = "a statement binds its parameters from named fields, in order";

    pub fn of(field: &Field) -> syn::Result<Bound> {
        let name = field.ident.clone().ok_or_else(|| Error::new_spanned(field, Bound::UNNAMED))?;
        let column = match &field.ty {
            Type::Reference(lent) => lent.elem.as_ref().clone(),
            owned => owned.clone(),
        };
        Ok(Bound { name, column })
    }

    pub fn bound(&self) -> TokenStream {
        let name = &self.name;
        quote!(#name)
    }

    pub fn encoded(&self) -> TokenStream {
        let Bound { name, column } = self;
        let encode = quote!(::store_ports::IntoArgument::into_argument);
        let raw = quote!(::store_ports::Column);
        quote!(#encode(<#column as #raw>::raw(#name)))
    }
}
