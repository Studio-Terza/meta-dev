use proc_macro2::{Ident, TokenStream};
use quote::{format_ident, quote};
use syn::{Data, DeriveInput, Error, Field, Fields, Type};

use crate::{Expansion, Input};

#[derive(Debug)]
pub struct Asking;

#[derive(Debug)]
struct Asked<'input> {
    field: &'input Ident,
    request: &'input Type,
}

impl Asking {
    const ASKS: &'static str = "asks";
    const UNASKED: &'static str = "a state marks the fields it asks with #[asks], one at least";
    const UNNAMED: &'static str = "a state is a struct with named fields";

    fn asked(field: &Field) -> Option<Asked<'_>> {
        field.attrs.iter().find(|attribute| attribute.path().is_ident(Asking::ASKS))?;
        Some(Asked { field: field.ident.as_ref()?, request: &field.ty })
    }
}

#[derive(Debug)]
struct Gathered<'input> {
    state: &'input DeriveInput,
    asked: Vec<Asked<'input>>,
}

impl Gathered<'_> {
    fn name(&self) -> Ident {
        format_ident!("{}Asks", self.state.ident)
    }

    fn declared(&self) -> TokenStream {
        let (name, visible) = (self.name(), &self.state.vis);
        let fields = self.asked.iter().map(|asked| asked.field);
        let held: Vec<Ident> = (0..self.asked.len()).map(|at| format_ident!("Answer{at}")).collect();
        quote! {
            #[derive(::core::fmt::Debug)]
            #visible struct #name<#(#held),*> { #(#fields: #held),* }
        }
    }

    fn joined(&self) -> TokenStream {
        let name = self.name();
        let fields: Vec<&Ident> = self.asked.iter().map(|asked| asked.field).collect();
        let requests = self.asked.iter().map(|asked| asked.request);
        quote! {
            type Answer = #name<#(<#requests as ::machine::Request>::Answer),*>;

            fn asked(&self, now: ::timer_ports::Wall) -> ::machine::Asked {
                ::machine::Asked::gathered(::std::vec![#(::machine::Request::asked(&self.#fields, now)),*])
            }

            fn heard(&self, answered: &::machine::Answered, now: ::timer_ports::Wall) -> Self::Answer {
                let asked = [#(::machine::Request::asked(&self.#fields, now)),*];
                let mut split = ::machine::Answered::split(answered, &asked).into_iter();
                let mut part = || split.next().unwrap_or_else(::machine::Answered::idle);
                #name { #(#fields: ::machine::Request::heard(&self.#fields, &part(), now)),* }
            }
        }
    }
}

impl Asked<'_> {
    fn passed(&self) -> TokenStream {
        let Asked { field, request } = self;
        quote! {
            type Answer = <#request as ::machine::Request>::Answer;

            fn asked(&self, now: ::timer_ports::Wall) -> ::machine::Asked {
                ::machine::Request::asked(&self.#field, now)
            }

            fn heard(&self, answered: &::machine::Answered, now: ::timer_ports::Wall) -> Self::Answer {
                ::machine::Request::heard(&self.#field, answered, now)
            }
        }
    }
}

impl Expansion for Input<Asking> {
    fn expansion(self) -> syn::Result<TokenStream> {
        let input = self.into_inner();
        let named = match &input.data {
            Data::Struct(data) => match &data.fields {
                Fields::Named(named) => Ok(named),
                Fields::Unnamed(_) | Fields::Unit => Err(Error::new_spanned(&input.ident, Asking::UNNAMED)),
            },
            Data::Enum(_) | Data::Union(_) => Err(Error::new_spanned(&input.ident, Asking::UNNAMED)),
        }?;
        let gathered = Gathered { state: &input, asked: named.named.iter().filter_map(Asking::asked).collect() };
        let (declared, requesting) = match gathered.asked.as_slice() {
            [] => return Err(Error::new_spanned(&input.ident, Asking::UNASKED)),
            [asked] => (TokenStream::new(), asked.passed()),
            [_, ..] => (gathered.declared(), gathered.joined()),
        };
        let name = &input.ident;
        let (implemented, arguments, bounds) = input.generics.split_for_impl();
        Ok(quote! {
            #declared

            impl #implemented ::machine::Request for #name #arguments #bounds {
                #requesting
            }
        })
    }
}
