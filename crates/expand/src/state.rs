use proc_macro2::TokenStream;
use quote::{ToTokens, quote};
use syn::{Data, DeriveInput, Error, Fields, GenericArgument, PathArguments, Result, Type};

use crate::Expansion;

#[derive(Debug)]
pub struct Next;

impl Next {
    const ENDED: &'static str = "Ended";
    const UNBRANCHED: &'static str = "a Next enum holds only states and outcomes, each variant one unnamed field: Variant(State) or Variant(Ended<Outcome>)";

    fn outcome<'written>(held: &[&'written Type]) -> Option<&'written Type> {
        let segments = held.iter().filter_map(|written| match written {
            Type::Path(path) => path.path.segments.last(),
            _ => None,
        });
        let ended = segments.filter(|segment| segment.ident == Next::ENDED);
        let mut arguments = ended.filter_map(|segment| match &segment.arguments {
            PathArguments::AngleBracketed(angled) => Some(&angled.args),
            PathArguments::None | PathArguments::Parenthesized(_) => None,
        });
        arguments.find_map(|given| {
            given.iter().find_map(|argument| match argument {
                GenericArgument::Type(outcome) => Some(outcome),
                _ => None,
            })
        })
    }
}

impl Expansion for Next {
    fn expansion(input: DeriveInput) -> Result<TokenStream> {
        let Data::Enum(shape) = &input.data else {
            return Err(Error::new_spanned(&input.ident, Next::UNBRANCHED));
        };
        let branches = shape
            .variants
            .iter()
            .map(|variant| match &variant.fields {
                Fields::Unnamed(fields) if fields.unnamed.len() == 1 => {
                    Ok((&variant.ident, fields.unnamed.iter().map(|field| &field.ty).collect::<Vec<&Type>>()))
                }
                Fields::Unnamed(_) | Fields::Named(_) | Fields::Unit => {
                    Err(Error::new_spanned(variant, Next::UNBRANCHED))
                }
            })
            .collect::<Result<Vec<_>>>()?;
        let held: Vec<&Type> = branches.iter().flat_map(|(_, types)| types.iter().copied()).collect();
        let first = held.first().ok_or_else(|| Error::new_spanned(&input.ident, Next::UNBRANCHED))?;
        let ended = Next::outcome(&held)
            .map_or_else(|| quote!(<#first as ::machine::Driven>::Ended), ToTokens::to_token_stream);
        let arms =
            branches.iter().map(|(variant, _)| quote!(Self::#variant(next) => ::machine::Driven::driven(next, tape)));
        let name = &input.ident;
        let (implemented, arguments, bounds) = input.generics.split_for_impl();
        Ok(quote! {
            impl #implemented ::machine::Driven for #name #arguments #bounds {
                type Ended = #ended;

                fn driven<Answers: ::machine::Answerer>(
                    self,
                    tape: ::machine::Tape<Answers>,
                ) -> ::machine::Played<#ended> {
                    match self { #(#arms,)* }
                }
            }
        })
    }
}
