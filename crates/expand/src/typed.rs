use proc_macro2::TokenStream;
use quote::ToTokens;
use syn::parse::{Parse, ParseStream};
use syn::{Error, GenericArgument, PathArguments, Type};

use crate::named::Named;
use crate::refused::Refused;

#[derive(Clone, Debug)]
pub(crate) struct Typed(Type);

#[derive(Debug)]
pub(crate) struct Applied {
    pub called: Named,
    pub to: Vec<Typed>,
}

#[derive(Debug)]
pub(crate) struct Mapped {
    pub key: Typed,
    pub state: Typed,
}

#[derive(strum::Display, strum::VariantArray, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Applying {
    BTreeMap,
    Ended,
}

#[derive(Debug, thiserror::Error)]
enum Refusal {
    #[error("a Keyed field is a BTreeMap<Key, State>")]
    Unmapped,
}

impl Typed {
    pub(crate) fn applied(&self) -> Option<Applied> {
        let Type::Path(path) = &self.0 else { return None };
        let last = path.path.segments.last()?;
        let PathArguments::AngleBracketed(angled) = &last.arguments else { return None };
        let types = angled.args.iter().filter_map(|argument| match argument {
            GenericArgument::Type(argued) => Some(Typed(argued.clone())),
            _ => None,
        });
        Some(Applied { called: Named::from(last.ident.clone()), to: types.collect() })
    }

    pub(crate) fn lent(self) -> Typed {
        match self.0 {
            Type::Reference(lent) => Typed(*lent.elem),
            owned => Typed(owned),
        }
    }
}

impl TryFrom<&Typed> for Mapped {
    type Error = Refused;

    fn try_from(written: &Typed) -> Result<Mapped, Refused> {
        let map = written.applied().filter(|applied| applied.called.among() == Some(Applying::BTreeMap));
        match map.map(|applied| applied.to).as_deref() {
            Some([key, state]) => Ok(Mapped { key: key.clone(), state: state.clone() }),
            _ => Err(Refused::at(written, Refusal::Unmapped)),
        }
    }
}

impl From<Type> for Typed {
    fn from(written: Type) -> Typed {
        Typed(written)
    }
}

impl Parse for Typed {
    fn parse(input: ParseStream<'_>) -> Result<Typed, Error> {
        input.parse().map(Typed)
    }
}

impl ToTokens for Typed {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        self.0.to_tokens(tokens);
    }
}
