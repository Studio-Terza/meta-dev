#![deny(clippy::wildcard_enum_match_arm)]

pub mod shell;
mod unlexed;

use std::str::FromStr;

use invariants::Ignoring;
use json_ports::Provenance;
pub use json_ports::{Grammar, Listing, Unread};
use logos::Logos;

use unlexed::Unlexed;

pub trait Whole<'text>: Logos<'text, Source = str, Extras = ()> + Provenance {
    #[must_use]
    fn lexed(text: &'text str) -> Option<Vec<Self>> {
        Self::lexer(text).collect::<Result<Vec<Self>, Self::Error>>().ignoring(Unlexed::NotThisGrammar)
    }

    #[must_use]
    fn known(text: &'text str) -> Vec<Self> {
        Self::lexer(text).filter_map(|lexed| lexed.ignoring(Unlexed::NotThisGrammar)).collect()
    }

    #[must_use]
    fn exactly<const COUNT: usize>(text: &'text str) -> Option<[Self; COUNT]> {
        <[Self; COUNT]>::try_from(Self::lexed(text)?).ignoring(Unlexed::OtherShape)
    }

    #[must_use]
    fn of(text: &'text str) -> Option<Self> {
        Self::exactly(text).map(|[token]| token)
    }
}

impl<'text, Token: Logos<'text, Source = str, Extras = ()> + Provenance> Whole<'text> for Token {}

pub trait Spelt: FromStr + Provenance {
    #[must_use]
    fn spelled(slice: &str) -> Option<Self> {
        slice.parse::<Self>().ignoring(Unlexed::Refused)
    }

    fn lined(text: &str) -> Result<Vec<Self>, Self::Err> {
        Whole::known(text).into_iter().map(|Piece::Line(line)| line.parse()).collect()
    }

    #[must_use]
    fn first(text: &str) -> Option<Result<Self, Self::Err>> {
        Whole::known(text).into_iter().next().map(|Piece::Line(line)| line.parse())
    }
}

impl<Named: FromStr + Provenance> Spelt for Named {}

#[derive(Logos, json_derive::Foreign, Clone, Copy, Debug, PartialEq, Eq)]
enum Piece<'text> {
    #[regex("[^\n]*\n", |line| line.slice().get(..line.slice().len() - 1), allow_greedy = true)]
    #[regex("[^\n]+", |line| line.slice(), allow_greedy = true)]
    Line(&'text str),
}
