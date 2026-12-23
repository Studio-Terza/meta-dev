extern crate proc_macro;

use std::str::FromStr;

use proc_macro::TokenStream as Compiled;
use proc_macro2::{Group, Ident, LexError, TokenStream};
use quote::{ToTokens, quote};
use syn::parse::{Parse, ParseStream};
use syn::{Error, Expr, Token, Type, parse2};

use crate::refused::Refused;

#[derive(derive_more::Display, Clone, Debug, Default)]
pub struct Written(TokenStream);

impl Written {
    pub(crate) fn read<Reading: Parse>(&self) -> Result<Reading, Refused> {
        Ok(parse2(self.0.clone())?)
    }
}

impl Parse for Written {
    fn parse(input: ParseStream<'_>) -> Result<Written, Error> {
        let (typing, calling) = (input.fork(), input.fork());
        let typed = typing.parse::<Type>().is_ok_and(|_read| typing.is_empty() || typing.peek(Token![,]));
        let called = calling.parse::<Ident>().is_ok_and(|_name| {
            calling.parse::<Group>().is_ok_and(|_given| calling.is_empty() || calling.peek(Token![,]))
        });
        if typed {
            input.parse::<Type>().map(|written| Written(written.into_token_stream()))
        } else if called {
            let (name, given) = (input.parse::<Ident>()?, input.parse::<Group>()?);
            Ok(Written(quote!(#name #given)))
        } else {
            input.parse::<Expr>().map(|written| Written(written.into_token_stream()))
        }
    }
}

impl ToTokens for Written {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        self.0.to_tokens(tokens);
    }
}

impl FromStr for Written {
    type Err = LexError;

    fn from_str(text: &str) -> Result<Written, LexError> {
        text.parse().map(Written)
    }
}

impl From<TokenStream> for Written {
    fn from(tokens: TokenStream) -> Written {
        Written(tokens)
    }
}

impl From<Compiled> for Written {
    fn from(tokens: Compiled) -> Written {
        Written(tokens.into())
    }
}

impl From<Written> for Compiled {
    fn from(written: Written) -> Compiled {
        written.0.into()
    }
}

impl From<Result<Written, Refused>> for Written {
    fn from(expanded: Result<Written, Refused>) -> Written {
        match expanded {
            Ok(written) => written,
            Err(refused) => Written(refused.into_token_stream()),
        }
    }
}
