use std::fmt;

use proc_macro2::{Ident, Span, TokenStream};
use quote::{IdentFragment, ToTokens, format_ident};
use syn::parse::{Parse, ParseStream};
use syn::{Member, Result};
use variant_ports::Enumerated;

#[derive(derive_more::Display, Clone, Debug, PartialEq, Eq)]
#[display("{}", _0.to_token_stream())]
pub(crate) struct Named(Member);

impl Named {
    pub(crate) fn among<Known: Enumerated + Copy + fmt::Display>(&self) -> Option<Known> {
        let spelled = self.to_string();
        Known::every().into_iter().find(|known| known.to_string() == spelled)
    }
}

#[derive(derive_more::Display, Clone, Copy, Debug)]
pub(crate) enum Made<Part> {
    #[display("drawn{_0}")]
    Drawn(Part),
    #[display("Held{_0}")]
    Held(Part),
    #[display("heard_{_0}")]
    Heard(Part),
    #[display("{_0}Patch")]
    Patch(Part),
    #[display("{_0}Raw")]
    Raw(Part),
}

impl<Part: fmt::Display> From<Made<Part>> for Named {
    fn from(made: Made<Part>) -> Named {
        Named(Member::Named(format_ident!("{}", made.to_string())))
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
