use file_ports::Text;
use invariants::Ignoring;
use json_derive::Foreign;
use logos::Logos;
use number_ports::Ordinal;

use crate::{Grammar, Unlexed, Unread, Whole};

#[derive(Logos, Clone, Debug, PartialEq, Eq)]
enum Cite {
    #[regex("[a-z0-9-]+", |lexer| Text::from(lexer.slice()))]
    Project(Text),
    #[regex("#D[0-9]+", |lexer| lexer.slice().get(2..).and_then(|number| number.parse::<Ordinal>().ignoring(Unlexed::OutOfRange)))]
    Detail(Ordinal),
}

#[derive(Logos, Clone, Debug, PartialEq, Eq)]
#[logos(skip r"[, ]+")]
enum Listed {
    #[regex("[a-z0-9-]+#D[0-9]+", |lexer| Text::from(lexer.slice()))]
    Cite(Text),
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

#[derive(Foreign, derive_more::Display, Clone, Debug, PartialEq, Eq)]
#[display("{project}#D{detail}{delivery}")]
pub struct Cited {
    project: Text,
    detail: Ordinal,
    delivery: Delivery,
}

impl Grammar for Cited {
    type Unread = Unread;

    fn parsed(text: &Text) -> Result<Cited, Unread> {
        match Whole::tokens(text).ok_or(Unread)?.as_slice() {
            [Cite::Project(project), Cite::Detail(detail)] => {
                Ok(Cited { project: project.clone(), detail: *detail, delivery: Delivery::Complete })
            }
            [..] => Err(Unread),
        }
    }
}

impl Cited {
    #[must_use]
    pub fn new(named: &Text, detail: Ordinal, delivery: Delivery) -> Option<Cited> {
        match Whole::sole(named)? {
            Cite::Project(project) => Some(Cited { project, detail, delivery }),
            Cite::Detail(_) => None,
        }
    }

    #[must_use]
    pub fn each(text: &Text) -> Vec<Cited> {
        let listed: Vec<Listed> =
            Listed::lexer(text.as_ref()).filter_map(|token| token.ignoring(Unlexed::NotThisGrammar)).collect();
        let later: &[Listed] = listed.split_first().map_or_default(|(_first, rest)| rest);
        let following = later.iter().map(Some).chain([None]);
        listed
            .iter()
            .zip(following)
            .filter_map(|(token, next)| match (token, next) {
                (Listed::Cite(cite), Some(Listed::Part)) => {
                    Cited::read(cite).map(|cited| Cited { delivery: Delivery::Partial, ..cited })
                }
                (Listed::Cite(cite), _) => Cited::read(cite),
                (Listed::Part, _) => None,
            })
            .collect()
    }

    pub fn made<Held>(&self, built: impl FnOnce(&Text, Ordinal, Delivery) -> Held) -> Held {
        built(&self.project, self.detail, self.delivery)
    }
}
