use proc_macro2::TokenStream;
use quote::{ToTokens, quote};
use syn::parse::{Parse, ParseStream};
use syn::{Error, Field, Generics, Ident, ItemEnum, Type, Variant};

#[derive(Debug)]
pub struct Next {
    ident: Ident,
    generics: Generics,
    branches: Vec<Ident>,
    ended: Type,
}

#[derive(Debug)]
struct Branch {
    ident: Ident,
    held: Type,
}

impl Next {
    const ENDED: &'static str = "Ended";
    const UNENDED: &'static str = "a Next enum ends in its variant Ended(Ended<Outcome>)";
    const UNBRANCHED: &'static str = "each variant of a Next enum holds one state: Variant(State)";
}

impl TryFrom<Variant> for Branch {
    type Error = Error;

    fn try_from(Variant { ident, fields, .. }: Variant) -> syn::Result<Branch> {
        match <[Field; 1]>::try_from(Vec::from_iter(fields)) {
            Ok([Field { ident: None, ty, .. }]) => Ok(Branch { ident, held: ty }),
            Ok([Field { ident: Some(_), .. }]) | Err(_) => Err(Error::new_spanned(ident, Next::UNBRANCHED)),
        }
    }
}

impl Parse for Next {
    fn parse(input: ParseStream<'_>) -> syn::Result<Next> {
        let ItemEnum { ident, generics, variants, .. } = input.parse()?;
        let branches = variants.into_iter().map(Branch::try_from).collect::<syn::Result<Vec<Branch>>>()?;
        let ending = branches.iter().find(|branch| branch.ident == Next::ENDED);
        let ended = ending.ok_or_else(|| Error::new_spanned(&ident, Next::UNENDED))?.held.clone();
        Ok(Next { ident, generics, branches: branches.into_iter().map(|branch| branch.ident).collect(), ended })
    }
}

impl ToTokens for Next {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        let Next { ident, generics, branches, ended } = self;
        let (implemented, arguments, bounds) = generics.split_for_impl();
        quote! {
            impl #implemented ::machine::Driven for #ident #arguments #bounds {
                type Ended = <#ended as ::machine::Driven>::Ended;

                fn driven<Answers: ::machine::Answerer>(
                    self,
                    tape: ::machine::Tape<'_, Answers>,
                ) -> ::machine::Played<<Self as ::machine::Driven>::Ended> {
                    match self { #(Self::#branches(next) => ::machine::Driven::driven(next, tape),)* }
                }
            }
        }
        .to_tokens(tokens);
    }
}
