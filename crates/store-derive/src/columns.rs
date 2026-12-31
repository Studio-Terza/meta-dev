use expand::Expansion;
use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::{Data, DataStruct, DeriveInput, Error, Fields, FieldsNamed};

#[derive(Debug)]
pub struct Columns;

impl Columns {
    const UNNAMED: &'static str = "a row of columns is a struct with named fields";
}

impl Expansion for Columns {
    fn expansion(input: DeriveInput) -> syn::Result<TokenStream> {
        let Data::Struct(DataStruct { fields: Fields::Named(FieldsNamed { named, .. }), .. }) = &input.data else {
            return Err(Error::new_spanned(&input, Columns::UNNAMED));
        };
        let DeriveInput { vis, ident, .. } = &input;
        let raw = format_ident!("{}Raw", ident);
        let visible = named.iter().map(|field| &field.vis);
        let names: Vec<_> = named.iter().map(|field| &field.ident).collect();
        let columns: Vec<_> = named.iter().map(|field| &field.ty).collect();
        Ok(quote! {
            #[derive(Debug)]
            #vis struct #raw {
                #(#visible #names: <#columns as ::store_ports::Column>::Raw,)*
            }

            impl ::store_ports::Columns for #ident {
                type Raw = #raw;

                fn from_raw(raw: #raw) -> ::core::result::Result<#ident, ::store_ports::ColumnFailure> {
                    ::core::result::Result::Ok(#ident {
                        #(#names: <#columns as ::store_ports::Column>::from_raw(raw.#names)?,)*
                    })
                }
            }
        })
    }
}
