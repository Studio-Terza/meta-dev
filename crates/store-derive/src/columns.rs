use proc_macro2::TokenStream;
use quote::{ToTokens, format_ident, quote};
use syn::parse::{Parse, ParseStream};
use syn::{Error, Field, Fields, Ident, ItemStruct, Visibility};

#[derive(Debug)]
pub struct Columns {
    visible: Visibility,
    ident: Ident,
    fields: Vec<Field>,
}

impl Columns {
    const UNNAMED: &'static str = "a row of columns is a struct with named fields";
}

impl Parse for Columns {
    fn parse(input: ParseStream<'_>) -> syn::Result<Columns> {
        let ItemStruct { vis, ident, fields, .. } = input.parse()?;
        match fields {
            Fields::Named(named) => Ok(Columns { visible: vis, ident, fields: named.named.into_iter().collect() }),
            Fields::Unnamed(_) | Fields::Unit => Err(Error::new_spanned(ident, Columns::UNNAMED)),
        }
    }
}

impl ToTokens for Columns {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        let Columns { visible, ident, fields } = self;
        let raw = format_ident!("{ident}Raw");
        let shown = fields.iter().map(|field| &field.vis);
        let names: Vec<&Option<Ident>> = fields.iter().map(|field| &field.ident).collect();
        let columns = fields.iter().map(|field| &field.ty);
        quote! {
            #[derive(Debug)]
            #visible struct #raw {
                #(#shown #names: <#columns as ::store_ports::Column>::Raw,)*
            }

            impl ::store_ports::Columns for #ident {
                type Raw = #raw;

                fn from_raw(raw: #raw) -> ::core::result::Result<Self, ::store_ports::ColumnFailure> {
                    ::core::result::Result::Ok(Self {
                        #(#names: ::store_ports::Column::from_raw(raw.#names)?,)*
                    })
                }
            }
        }
        .to_tokens(tokens);
    }
}
