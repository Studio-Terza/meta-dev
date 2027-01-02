#![deny(clippy::wildcard_enum_match_arm)]

pub mod shell;

use std::str::FromStr;

use json_ports::Provenance;
pub use json_ports::{Grammar, Listing, Unread};
use logos::Logos;

pub trait Whole<'text>: Logos<'text, Source = str, Extras = ()> + Provenance {
    #[must_use]
    fn pieces(text: &'text str) -> Vec<Option<Self>> {
        let lexed = Self::lexer(text).map(|piece| match piece {
            Ok(token) => Some(token),
            Err(_) => None,
        });
        lexed.collect()
    }

    #[must_use]
    fn lexed(text: &'text str) -> Option<Vec<Self>> {
        Self::pieces(text).into_iter().collect()
    }

    #[must_use]
    fn known(text: &'text str) -> Vec<Self> {
        Self::pieces(text).into_iter().flatten().collect()
    }

    #[must_use]
    fn of(text: &'text str) -> Option<Self> {
        let mut tokens = Self::lexed(text)?;
        tokens.pop().filter(|_token| tokens.is_empty())
    }
}

impl<'text, Token: Logos<'text, Source = str, Extras = ()> + Provenance> Whole<'text> for Token {}

pub trait Spelt: FromStr + Provenance {
    #[must_use]
    fn spelled(slice: &str) -> Option<Self> {
        match slice.parse() {
            Ok(held) => Some(held),
            Err(_) => None,
        }
    }

    fn lined(text: &str) -> Result<Vec<Self>, Self::Err> {
        Whole::known(text).into_iter().map(|Piece::Line(line)| line.parse()).collect()
    }
}

impl<Named: FromStr + Provenance> Spelt for Named {}

#[derive(Logos, json_derive::Foreign, Clone, Copy, Debug, PartialEq, Eq)]
enum Piece<'text> {
    #[regex("[^\n]*\n", |line| line.slice().get(..line.slice().len() - 1), allow_greedy = true)]
    #[regex("[^\n]+", |line| line.slice(), allow_greedy = true)]
    Line(&'text str),
}
