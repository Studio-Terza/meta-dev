use std::fmt;
use std::num::NonZeroU32;

use invariants::Ignoring;
use json_derive::Foreign;
use logos::Logos;

use crate::{Grammar, Unlexed, Unread, Whole};

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Cite<'text> {
    #[regex("[a-z0-9-]+", |lexer| lexer.slice())]
    Project(&'text str),
    #[regex("#D[0-9]+", |lexer| lexer.slice().get(2..).and_then(Cited::numbered))]
    Detail(NonZeroU32),
}

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
#[logos(skip r"[, ]+")]
enum Listed<'text> {
    #[regex("[a-z0-9-]+#D[0-9]+", |lexer| lexer.slice())]
    Cite(&'text str),
    #[token("(part)")]
    Part,
}

#[derive(strum::Display, Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Delivery {
    #[strum(serialize = "")]
    Complete,
    #[strum(serialize = " (part)")]
    Partial,
}

#[derive(Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cited<'text> {
    project: &'text str,
    detail: NonZeroU32,
    delivery: Delivery,
}

impl<'text> Grammar<'text> for Cited<'text> {
    type Unread = Unread;

    fn parsed(text: &'text str) -> Result<Cited<'text>, Unread> {
        match Whole::exactly(text).ok_or(Unread)? {
            [Cite::Project(project), Cite::Detail(detail)] => {
                Ok(Cited { project, detail, delivery: Delivery::Complete })
            }
            [Cite::Project(_) | Cite::Detail(_), _] => Err(Unread),
        }
    }
}

impl<'text> Cited<'text> {
    #[must_use]
    pub fn new(project: &'text str, detail: NonZeroU32, delivery: Delivery) -> Option<Cited<'text>> {
        match Whole::exactly(project)? {
            [Cite::Project(_)] => Some(Cited { project, detail, delivery }),
            [Cite::Detail(_)] => None,
        }
    }

    #[must_use]
    pub fn each(text: &'text str) -> Vec<Cited<'text>> {
        let listed: Vec<Listed<'text>> =
            Listed::lexer(text).filter_map(|token| token.ignoring(Unlexed::NotThisGrammar)).collect();
        let following = listed.iter().skip(1).map(Some).chain([None]);
        listed
            .iter()
            .zip(following)
            .filter_map(|(token, next)| match (token, next) {
                (Listed::Cite(cite), Some(Listed::Part)) => Cited::read(cite).map(Cited::partial),
                (Listed::Cite(cite), _) => Cited::read(cite),
                (Listed::Part, _) => None,
            })
            .collect()
    }

    fn partial(self) -> Cited<'text> {
        Cited { delivery: Delivery::Partial, ..self }
    }

    #[must_use]
    pub fn delivered(&self, deliveries: &[Delivery]) -> Option<&Cited<'text>> {
        Some(self).filter(|cited| deliveries.contains(&cited.delivery))
    }

    #[must_use]
    pub fn made<Held: Citing<'text>>(&self) -> Held {
        Held::cited(self.project, self.detail, self.delivery)
    }

    fn numbered(digits: &str) -> Option<NonZeroU32> {
        digits.parse::<NonZeroU32>().ignoring(Unlexed::OutOfRange)
    }
}

pub trait Citing<'text>: Sized {
    fn cited(project: &'text str, detail: NonZeroU32, delivery: Delivery) -> Self;
}

impl fmt::Display for Cited<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}#D{}{}", self.project, self.detail, self.delivery)
    }
}
