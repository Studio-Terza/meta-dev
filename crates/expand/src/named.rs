use std::fmt;

use proc_macro2::{Ident, Span, TokenStream};
use quote::{IdentFragment, ToTokens};
use syn::parse::{Parse, ParseStream};
use syn::{Member, Result};
use variant_ports::Enumerated;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Named(Member);

impl Named {
    pub(crate) fn among<Known: Enumerated + Copy + fmt::Display>(&self) -> Option<Known> {
        let spelled = self.0.to_token_stream().to_string();
        Known::VARIANTS.iter().copied().find(|known| known.to_string() == spelled)
    }
}

impl From<Ident> for Named {
    fn from(ident: Ident) -> Named {
        Named(Member::Named(ident))
    }
}

impl From<Member> for Named {
    fn from(member: Member) -> Named {
        Named(member)
    }
}

impl Parse for Named {
    fn parse(input: ParseStream<'_>) -> Result<Named> {
        input.parse().map(Named)
    }
}

impl ToTokens for Named {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        self.0.to_tokens(tokens);
    }
}

impl IdentFragment for Named {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        IdentFragment::fmt(&self.0, formatter)
    }

    fn span(&self) -> Option<Span> {
        IdentFragment::span(&self.0)
    }
}
