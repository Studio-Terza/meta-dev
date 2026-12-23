use std::fmt;

use proc_macro2::TokenStream;
use quote::ToTokens;
use syn::Error;

#[derive(Debug, thiserror::Error)]
#[error(transparent)]
pub(crate) struct Refused(#[from] Error);

impl Refused {
    pub(crate) fn at(place: &impl ToTokens, why: impl fmt::Display) -> Refused {
        Refused(Error::new_spanned(place, why))
    }
}

impl From<Refused> for Error {
    fn from(refused: Refused) -> Error {
        refused.0
    }
}

impl ToTokens for Refused {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        self.0.to_compile_error().to_tokens(tokens);
    }
}
