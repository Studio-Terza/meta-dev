use expand::Expansion;
use proc_macro2::TokenStream;
use quote::quote;
use syn::{Data, DeriveInput, Error, Type, TypePath};

#[derive(Debug)]
pub struct Storing;

impl Storing {
    const INTEGRAL: [&'static str; 3] = ["i64", "u32", "NonZeroU32"];
    const TEXTUAL: [&'static str; 1] = ["String"];
    const UNWRAPPED: &'static str = "a stored column is a struct with exactly one field";

    fn raw(inner: &Type) -> TokenStream {
        let leaf = match inner {
            Type::Path(TypePath { path, .. }) => path.segments.last().map(|segment| &segment.ident),
            _ => None,
        };
        let among = |names: &[&str]| leaf.filter(|spelled| names.iter().any(|name| *spelled == name));
        let integral = among(&Storing::INTEGRAL).map(|_leaf| quote!(::store_ports::Integral));
        let textual = among(&Storing::TEXTUAL).map(|_leaf| quote!(::store_ports::Textual));
        integral.or(textual).unwrap_or_else(|| quote!(<#inner as ::store_ports::Column>::Raw))
    }
}

impl Expansion for Storing {
    fn expansion(input: DeriveInput) -> syn::Result<TokenStream> {
        let name = &input.ident;
        let held: Vec<&Type> = match &input.data {
            Data::Struct(shape) => shape.fields.iter().map(|field| &field.ty).collect(),
            Data::Enum(_) | Data::Union(_) => Vec::new(),
        };
        let [inner] = held.as_slice() else { return Err(Error::new_spanned(name, Storing::UNWRAPPED)) };
        let (implemented, arguments, bounds) = input.generics.split_for_impl();
        let raw = Storing::raw(inner);
        Ok(quote! {
            impl #implemented ::store_ports::Column for #name #arguments #bounds {
                type Raw = #raw;

                fn argument(&self) -> ::core::result::Result<::store_ports::Argument, ::store_ports::ColumnFailure> {
                    ::store_ports::Argument::written(self)
                }

                fn from_raw(raw: Self::Raw) -> ::core::result::Result<Self, ::store_ports::ColumnFailure> {
                    raw.read()
                }
            }
        })
    }
}
