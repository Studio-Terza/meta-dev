use std::fmt;

use file_ports::{Joint, Text};
use proc_macro2::TokenStream;
use quote::ToTokens;
use syn::parse::{Parse, ParseStream};
use syn::punctuated::Punctuated;
use syn::{Attribute, Error, LitStr, Meta, Token, parenthesized, parse2, token};
use variant_ports::Enumerated;

use crate::named::Named;
use crate::refused::Refused;
use crate::written::Written;

#[derive(Clone, Debug)]
pub(crate) struct Marks(Vec<Attribute>);

#[derive(strum::Display, Clone, Copy, Debug)]
#[strum(serialize_all = "lowercase")]
pub(crate) enum Marker {
    Ask,
    Asks,
    Built,
    Configured,
    Edge,
    Embedded,
    Keyed,
    Measure,
    Newtype,
    Protocol,
    Request,
    Schema,
    State,
    Statement,
}

#[derive(Clone, Debug)]
pub(crate) struct Settings<Key>(Vec<Said<Key>>);

#[derive(Clone, Debug)]
pub(crate) enum Said<Key> {
    Bare(Key),
    Valued(Key, Written),
}

#[derive(Debug)]
pub(crate) struct Listed<Each>(Vec<Each>);

#[derive(Clone, Debug)]
pub(crate) struct Worded(LitStr);

#[derive(Debug)]
pub(crate) struct Bare;

#[derive(Debug, thiserror::Error)]
enum Refusal {
    #[error("the settings here are {0}")]
    Unknown(Text),
    #[error("{0} takes a value")]
    Unvalued(Text),
}

impl Marks {
    pub(crate) fn read<Each: Parse, Held: FromIterator<Each>>(&self, marker: Marker) -> Result<Held, Refused> {
        let wanted = self.0.iter().filter(|attribute| attribute.path().is_ident(&marker.to_string()));
        let parsed = wanted.map(|attribute| match &attribute.meta {
            Meta::Path(_) => parse2(TokenStream::new()),
            Meta::List(_) | Meta::NameValue(_) => attribute.parse_args(),
        });
        Ok(parsed.collect::<Result<Held, Error>>()?)
    }
}

impl<Key: Copy + PartialEq + fmt::Display> Settings<Key> {
    pub(crate) fn said(&self, wanted: Key) -> Option<&Said<Key>> {
        self.0.iter().rev().find(|said| match said {
            Said::Bare(key) | Said::Valued(key, _) => *key == wanted,
        })
    }

    pub(crate) fn valued<Reading: Parse>(&self, wanted: Key) -> Result<Option<Reading>, Refused> {
        self.said(wanted).map(Written::try_from).transpose()?.map(|written| written.read()).transpose()
    }
}

impl<Key: fmt::Display> TryFrom<&Said<Key>> for Written {
    type Error = Refused;

    fn try_from(said: &Said<Key>) -> Result<Written, Refused> {
        match said {
            Said::Valued(_, written) => Ok(written.clone()),
            Said::Bare(key) => Err(Refused::at(&TokenStream::new(), Refusal::Unvalued(Text::told(key)))),
        }
    }
}

impl From<Vec<Attribute>> for Marks {
    fn from(attributes: Vec<Attribute>) -> Marks {
        Marks(attributes)
    }
}

impl<Key> FromIterator<Settings<Key>> for Settings<Key> {
    fn from_iter<Several: IntoIterator<Item = Settings<Key>>>(several: Several) -> Settings<Key> {
        Settings(several.into_iter().flat_map(|Settings(said)| said).collect())
    }
}

impl<Each> IntoIterator for Listed<Each> {
    type IntoIter = <Vec<Each> as IntoIterator>::IntoIter;
    type Item = Each;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

impl<Each: Parse> Parse for Listed<Each> {
    fn parse(input: ParseStream<'_>) -> Result<Listed<Each>, Error> {
        Punctuated::<Each, Token![,]>::parse_terminated(input).map(|listed| Listed(listed.into_iter().collect()))
    }
}

impl<Key: Enumerated + Copy + fmt::Display> Parse for Settings<Key> {
    fn parse(input: ParseStream<'_>) -> Result<Settings<Key>, Error> {
        input.parse().map(|Listed(said)| Settings(said))
    }
}

impl<Key: Enumerated + Copy + fmt::Display> Parse for Said<Key> {
    fn parse(input: ParseStream<'_>) -> Result<Said<Key>, Error> {
        let name: Named = input.parse()?;
        let known = || Refusal::Unknown(Joint::Listed.joining(Key::every()));
        let key = name.among().ok_or_else(|| Refused::at(&name, known()))?;
        if input.peek(Token![=]) {
            input.parse::<Token![=]>()?;
            input.parse().map(|written| Said::Valued(key, written))
        } else if input.peek(token::Paren) {
            let inside;
            parenthesized!(inside in input);
            inside.parse::<TokenStream>().map(|written| Said::Valued(key, Written::from(written)))
        } else {
            Ok(Said::Bare(key))
        }
    }
}

impl Parse for Bare {
    fn parse(_: ParseStream<'_>) -> Result<Bare, Error> {
        Ok(Bare)
    }
}

impl Parse for Worded {
    fn parse(input: ParseStream<'_>) -> Result<Worded, Error> {
        input.parse().map(Worded)
    }
}

impl From<&Worded> for Text {
    fn from(worded: &Worded) -> Text {
        Text::new(worded.0.value())
    }
}

impl ToTokens for Worded {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        LitStr::new(&self.0.value(), self.0.span()).to_tokens(tokens);
    }
}
