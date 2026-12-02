use std::fmt;
use std::num::NonZeroU32;

use derive::Foreign;
use invariants::Ignoring;
use logos::Logos;

use crate::lines::Lines;
use crate::{Grammar, Unlexed, Whole};

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Cite<'text> {
    #[regex("[a-z0-9-]+", |lexer| lexer.slice())]
    Project(&'text str),
    #[regex("#D[0-9]+", |lexer| lexer.slice().get(2..).and_then(Cited::numbered))]
    Detail(NonZeroU32),
    #[token(" (part)")]
    Part,
}

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Mark<'text> {
    #[regex("D[0-9]+", |lexer| lexer.slice(), priority = 10)]
    Detail(&'text str),
    #[token(" (")]
    Aside,
    #[regex("[^ ]+", |lexer| lexer.slice())]
    Word(&'text str),
    #[token(" ")]
    Space,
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

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Opening {
    #[regex("D[0-9][^ \t]*")]
    Detail,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spec {
    headings: Vec<Heading>,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("line {line}: `{opening}` opens a spec detail, but the line is not D<number>, a space and the detail's title")]
pub struct Unheaded {
    line: usize,
    opening: String,
}

#[derive(Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cited<'text> {
    project: &'text str,
    detail: NonZeroU32,
    delivery: Delivery,
}

#[derive(Foreign, Clone, Debug, PartialEq, Eq)]
pub struct Heading {
    detail: NonZeroU32,
    text: String,
}

impl<'text> Grammar<'text> for Cited<'text> {
    fn read(text: &'text str) -> Option<Cited<'text>> {
        let tokens: Vec<Cite<'text>> = Whole::tokens(text)?;
        match tokens.as_slice() {
            [Cite::Project(project), Cite::Detail(detail)] => {
                Some(Cited { project, detail: *detail, delivery: Delivery::Complete })
            }
            [Cite::Project(project), Cite::Detail(detail), Cite::Part] => {
                Some(Cited { project, detail: *detail, delivery: Delivery::Partial })
            }
            _ => None,
        }
    }
}

impl<'text> Cited<'text> {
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
    pub fn delivery(&self) -> Delivery {
        self.delivery
    }

    fn numbered(digits: &str) -> Option<NonZeroU32> {
        digits.parse::<NonZeroU32>().ignoring(Unlexed::OutOfRange)
    }

    #[must_use]
    pub fn project(&self) -> &'text str {
        self.project
    }

    #[must_use]
    pub fn detail(&self) -> NonZeroU32 {
        self.detail
    }
}

impl fmt::Display for Cited<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}#D{}", self.project, self.detail)
    }
}

impl Grammar<'_> for Heading {
    fn read(line: &str) -> Option<Heading> {
        match Whole::tokens(line)?.as_slice() {
            [Mark::Detail(opening), Mark::Space, rest @ ..] => {
                let detail = opening.get(1..).and_then(Cited::numbered)?;
                let text: String = rest.iter().take_while(|mark| **mark != Mark::Aside).map(Mark::text).collect();
                text.chars().next().map(|_said| Heading { detail, text })
            }
            _other => None,
        }
    }
}

impl Spec {
    pub fn read(text: &str) -> Result<Spec, Unheaded> {
        let headings = Lines::from(text).into_iter().enumerate().filter_map(|(at, line)| {
            let mut lexer = Opening::lexer(&line);
            let opened = lexer.next() == Some(Ok(Opening::Detail));
            let opening = lexer.slice().to_owned();
            opened.then(|| Heading::read(&line).ok_or(Unheaded { line: at + 1, opening }))
        });
        Ok(Spec { headings: headings.collect::<Result<_, Unheaded>>()? })
    }

    #[must_use]
    pub fn heading(&self, detail: NonZeroU32) -> Option<&Heading> {
        self.headings.iter().find(|heading| heading.detail == detail)
    }
}

impl<'text> Mark<'text> {
    fn text(&self) -> &'text str {
        match self {
            Mark::Detail(text) | Mark::Word(text) => text,
            Mark::Aside => " (",
            Mark::Space => " ",
        }
    }
}

impl fmt::Display for Heading {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "D{} {}", self.detail, self.text)
    }
}
