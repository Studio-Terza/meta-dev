use proc_macro2::TokenStream;
use quote::{ToTokens, quote};
use syn::{Data, Error, Fields, GenericArgument, PathArguments, Type};

use crate::clause::Clauses;
use crate::{Expansion, Input};

#[derive(Debug)]
pub struct State;

#[derive(Debug)]
pub struct Next;

impl State {
    const ATTRIBUTE: &'static str = "state";
    const ASKS: &'static str = "asks";
    const UNDECLARED: &'static str =
        "a state names its next and its step, and only those: #[state(to = Next, by = Type::step)]";
    const UNASKED: &'static str = "a state holds exactly one request, marked #[asks]";
}

impl Expansion for Input<State> {
    fn expansion(self) -> syn::Result<TokenStream> {
        let input = self.into_inner();
        let marked = input.attrs.iter().find(|attribute| attribute.path().is_ident(State::ATTRIBUTE));
        let attribute = marked.ok_or_else(|| Error::new_spanned(&input.ident, State::UNDECLARED))?;
        let (to, by) = match Clauses::read(attribute)? {
            Clauses { from: None, on: None, to: Some(to), by: Some(by) } => Ok((to, by)),
            Clauses { .. } => Err(Error::new_spanned(attribute, State::UNDECLARED)),
        }?;
        let Data::Struct(shape) = &input.data else {
            return Err(Error::new_spanned(&input.ident, State::UNASKED));
        };
        let asking: Vec<_> = shape
            .fields
            .iter()
            .filter(|field| field.attrs.iter().any(|marker| marker.path().is_ident(State::ASKS)))
            .collect();
        let (field, asks) = match (asking.as_slice(), &shape.fields) {
            ([only], Fields::Named(_)) => Ok((only.ident.as_ref().map(ToTokens::to_token_stream), &only.ty)),
            _ => Err(Error::new_spanned(&input.ident, State::UNASKED)),
        }?;
        let name = &input.ident;
        let (implemented, arguments, bounds) = input.generics.split_for_impl();
        Ok(quote! {
            impl #implemented ::machine::State for #name #arguments #bounds {
                type Asks = #asks;
                type Next = #to;

                fn asks(&self) -> #asks {
                    ::core::clone::Clone::clone(&self.#field)
                }

                fn next(self, answer: <#asks as ::machine::Request>::Answer) -> #to {
                    #by(self, answer)
                }
            }
        })
    }
}

impl Next {
    const ENDED: &'static str = "Ended";
    const UNBRANCHED: &'static str = "a Next enum holds only states and outcomes, each variant one unnamed field: Variant(State) or Variant(Ended<Outcome>)";

    fn outcome(written: &Type) -> Option<&Type> {
        let Type::Path(path) = written else { return None };
        let last = path.path.segments.last().filter(|segment| segment.ident == Next::ENDED)?;
        let PathArguments::AngleBracketed(angled) = &last.arguments else { return None };
        angled.args.iter().find_map(|argument| match argument {
            GenericArgument::Type(outcome) => Some(outcome),
            _ => None,
        })
    }
}

impl Expansion for Input<Next> {
    fn expansion(self) -> syn::Result<TokenStream> {
        let input = self.into_inner();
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
            .collect::<syn::Result<Vec<_>>>()?;
        let held: Vec<&Type> = branches.iter().flat_map(|(_, types)| types.iter().copied()).collect();
        let first = held.first().ok_or_else(|| Error::new_spanned(&input.ident, Next::UNBRANCHED))?;
        let ended = held
            .iter()
            .find_map(|written| Next::outcome(written))
            .map_or_else(|| quote!(<#first as ::machine::Driven>::Ended), ToTokens::to_token_stream);
        let arms =
            branches.iter().map(|(variant, _)| quote!(Self::#variant(next) => ::machine::Driven::driven(next, tape)));
        let name = &input.ident;
        let (implemented, arguments, bounds) = input.generics.split_for_impl();
        Ok(quote! {
            impl #implemented ::machine::Driven for #name #arguments #bounds {
                type Ended = #ended;

                fn driven(self, tape: ::machine::Tape<'_>) -> ::machine::Played<#ended> {
                    match self { #(#arms,)* }
                }
            }
        })
    }
}
