use proc_macro2::TokenStream;
use quote::{ToTokens, format_ident, quote};
use syn::parse::{Parse, ParseStream};
use syn::{Error, Field, Generics, Ident, ItemStruct, Type, Visibility};

#[derive(Debug)]
pub struct Asking {
    visible: Visibility,
    ident: Ident,
    generics: Generics,
    asked: Vec<Asked>,
}

#[derive(Debug)]
struct Asked {
    field: Ident,
    request: Type,
}

impl Asking {
    const ASKS: &'static str = "asks";
    const UNASKED: &'static str = "a state marks the named fields it asks with #[asks], one at least";
}

impl Asked {
    fn marked(Field { attrs, ident, ty, .. }: Field) -> Option<Asked> {
        attrs.iter().find(|attribute| attribute.path().is_ident(Asking::ASKS))?;
        ident.map(|field| Asked { field, request: ty })
    }
}

impl Parse for Asking {
    fn parse(input: ParseStream<'_>) -> syn::Result<Asking> {
        let ItemStruct { vis, ident, generics, fields, .. } = input.parse()?;
        let asked: Vec<Asked> = fields.into_iter().filter_map(Asked::marked).collect();
        match asked.as_slice() {
            [] => Err(Error::new_spanned(ident, Asking::UNASKED)),
            [_, ..] => Ok(Asking { visible: vis, ident, generics, asked }),
        }
    }
}

impl ToTokens for Asking {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        let Asking { visible, ident, generics, asked } = self;
        let (declared, answer, answered) = match asked.as_slice() {
            [Asked { field, request }] => (
                TokenStream::new(),
                quote!(<#request as ::machine::Request>::Answer),
                quote!(::machine::Request::answer(&self.#field, answers, now)),
            ),
            several => {
                let name = format_ident!("{ident}Asks");
                let fields: Vec<&Ident> = several.iter().map(|each| &each.field).collect();
                let requests = several.iter().map(|each| &each.request);
                (
                    quote! {
                        #[derive(::core::fmt::Debug)]
                        #visible struct #name { #(#fields: <#requests as ::machine::Request>::Answer),* }
                    },
                    name.to_token_stream(),
                    quote! {
                        ::core::result::Result::Ok(#name {
                            #(#fields: ::machine::Request::answer(&self.#fields, answers, now)?),*
                        })
                    },
                )
            }
        };
        let (implemented, arguments, bounds) = generics.split_for_impl();
        quote! {
            #declared

            impl #implemented ::machine::Request for #ident #arguments #bounds {
                type Answer = #answer;

                fn answer<A: ::machine::Answerer>(
                    &self,
                    answers: &A,
                    now: &mut ::timer_ports::Wall,
                ) -> ::core::result::Result<Self::Answer, ::machine::Exhausted> {
                    #answered
                }
            }
        }
        .to_tokens(tokens);
    }
}
