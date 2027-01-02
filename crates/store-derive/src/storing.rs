use proc_macro2::TokenStream;
use quote::{ToTokens, quote};
use syn::parse::{Parse, ParseStream};
use syn::{Error, Field, Ident, ItemStruct, Type};

#[derive(Debug)]
pub struct Storing {
    ident: Ident,
    inner: Type,
}

impl Storing {
    const INTEGRAL: [&'static str; 2] = ["i64", "NonZeroU32"];
    const TEXTUAL: [&'static str; 1] = ["String"];
    const UNWRAPPED: &'static str = "a stored column is a struct with exactly one field";

    fn raw(&self) -> TokenStream {
        let inner = &self.inner;
        let among = |names: &[&str]| {
            Some(inner).filter(
                |held| matches!(held, Type::Path(written) if names.iter().any(|name| written.path.is_ident(name))),
            )
        };
        let integral = among(&Storing::INTEGRAL).map(|_held| quote!(::store_ports::Integral));
        let textual = among(&Storing::TEXTUAL).map(|_held| quote!(::store_ports::Textual));
        integral.or(textual).unwrap_or_else(|| quote!(<#inner as ::store_ports::Column>::Raw))
    }
}

impl Parse for Storing {
    fn parse(input: ParseStream<'_>) -> syn::Result<Storing> {
        let ItemStruct { ident, fields, .. } = input.parse()?;
        let mut held = fields.into_iter();
        match (held.next(), held.next()) {
            (Some(Field { ty, .. }), None) => Ok(Storing { ident, inner: ty }),
            _ => Err(Error::new_spanned(ident, Storing::UNWRAPPED)),
        }
    }
}

impl ToTokens for Storing {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        let (ident, raw) = (&self.ident, self.raw());
        quote! {
            impl ::store_ports::Column for #ident {
                type Raw = #raw;

                fn argument(&self) -> ::core::result::Result<::store_ports::Argument, ::store_ports::ColumnFailure> {
                    ::store_ports::Argument::written(self)
                }

                fn from_raw(raw: Self::Raw) -> ::core::result::Result<Self, ::store_ports::ColumnFailure> {
                    raw.read()
                }
            }
        }
        .to_tokens(tokens);
    }
}
