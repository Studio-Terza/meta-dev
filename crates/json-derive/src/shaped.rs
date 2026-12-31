use proc_macro2::TokenStream;
use quote::{ToTokens, quote};
use syn::parse::{Parse, ParseStream};
use syn::{Data, DeriveInput, Error, Field, Fields, Generics, Ident, Type};

#[derive(Debug)]
pub struct Shaped {
    ident: Ident,
    generics: Generics,
    schema: Schema,
}

#[derive(Debug)]
enum Schema {
    Object(Vec<Field>),
    Wrapped(Box<Type>),
    Words(Vec<Ident>),
}

impl Shaped {
    const UNSHAPED: &'static str = "a schema is made from named fields, one wrapped value or bare variants";
}

impl Parse for Shaped {
    fn parse(input: ParseStream<'_>) -> syn::Result<Shaped> {
        let DeriveInput { ident, generics, data, .. } = input.parse()?;
        let unshaped = || Error::new_spanned(&ident, Shaped::UNSHAPED);
        let schema = match data {
            Data::Struct(shape) => match shape.fields {
                Fields::Named(fields) => Ok(Schema::Object(fields.named.into_iter().collect())),
                Fields::Unnamed(fields) => <[Field; 1]>::try_from(Vec::from_iter(fields.unnamed))
                    .map(|[field]| Schema::Wrapped(Box::new(field.ty)))
                    .map_err(|_fields| unshaped()),
                Fields::Unit => Err(unshaped()),
            },
            Data::Enum(shape) => {
                let bare = shape.variants.into_iter().map(|variant| match variant.fields {
                    Fields::Unit => Ok(variant.ident),
                    Fields::Named(_) | Fields::Unnamed(_) => Err(unshaped()),
                });
                bare.collect::<syn::Result<_>>().map(Schema::Words)
            }
            Data::Union(_) => Err(unshaped()),
        }?;
        Ok(Shaped { ident, generics, schema })
    }
}

impl ToTokens for Shaped {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        let Shaped { ident, generics, schema } = self;
        let shown = match schema {
            Schema::Object(fields) => {
                let names = fields.iter().map(|field| &field.ident);
                let types = fields.iter().map(|field| &field.ty);
                quote! {
                    ::json_ports::Schema::object(::std::collections::BTreeMap::from([
                        #((stringify!(#names), <#types as ::json_ports::Shaped>::schema())),*
                    ]))
                }
            }
            Schema::Wrapped(wrapped) => quote!(<#wrapped as ::json_ports::Shaped>::schema()),
            Schema::Words(variants) => quote! {
                ::json_ports::Schema::Word {
                    words: ::std::vec![#(::std::string::ToString::to_string(&#ident::#variants)),*],
                }
            },
        };
        let (implemented, arguments, _) = generics.split_for_impl();
        let predicates = generics.where_clause.iter().flat_map(|bounds| &bounds.predicates);
        let parameters = generics.type_params().map(|parameter| &parameter.ident);
        quote! {
            impl #implemented ::json_ports::Shaped for #ident #arguments
            where
                #(#predicates,)*
                #(#parameters: ::json_ports::Shaped,)*
            {
                fn schema() -> ::json_ports::Schema {
                    #shown
                }
            }
        }
        .to_tokens(tokens);
    }
}
