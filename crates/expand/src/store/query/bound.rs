use proc_macro2::TokenStream;
use quote::quote;
use syn::{Error, Field, Ident, Type};

#[derive(Debug)]
pub struct Bound {
    name: Ident,
    encoded: TokenStream,
}

impl Bound {
    const UNNAMED: &'static str = "a statement binds its parameters from named fields, in order";

    pub fn of(field: &Field) -> syn::Result<Bound> {
        let name = field.ident.clone().ok_or_else(|| Error::new_spanned(field, Bound::UNNAMED))?;
        let column = match &field.ty {
            Type::Reference(lent) => lent.elem.as_ref().clone(),
            owned => owned.clone(),
        };
        let encode = quote!(::store_ports::IntoArgument::into_argument);
        let raw = quote!(::store_ports::Column);
        let encoded = quote!(#encode(<#column as #raw>::raw(#name)));
        Ok(Bound { name, encoded })
    }

    pub fn name(&self) -> &Ident {
        &self.name
    }

    pub fn encoded(&self) -> &TokenStream {
        &self.encoded
    }
}
