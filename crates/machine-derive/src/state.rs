use expand::Expansion;
use proc_macro2::TokenStream;
use quote::{ToTokens, quote};
use syn::{Data, DeriveInput, Error, Fields, GenericArgument, Ident, PathArguments, Type};

#[derive(Debug)]
pub struct Next;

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

impl Expansion for Next {
    fn expansion(input: DeriveInput) -> syn::Result<TokenStream> {
        let Data::Enum(shape) = &input.data else {
            return Err(Error::new_spanned(&input.ident, Next::UNBRANCHED));
        };
        let branches = shape
            .variants
            .iter()
            .map(|variant| {
                let types: Vec<&Type> = variant.fields.iter().map(|field| &field.ty).collect();
                match (&variant.fields, types.as_slice()) {
                    (Fields::Unnamed(_), [held]) => Ok((&variant.ident, *held)),
                    _ => Err(Error::new_spanned(variant, Next::UNBRANCHED)),
                }
            })
            .collect::<syn::Result<Vec<(&Ident, &Type)>>>()?;
        let (_, first) = branches.first().ok_or_else(|| Error::new_spanned(&input.ident, Next::UNBRANCHED))?;
        let ended = branches
            .iter()
            .find_map(|(_, held)| Next::outcome(held))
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
                    tape: ::machine::Tape<'_, Answers>,
                ) -> ::machine::Played<#ended> {
                    match self { #(#arms,)* }
                }
            }
        })
    }
}
