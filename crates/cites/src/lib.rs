#![deny(clippy::wildcard_enum_match_arm)]

mod detail;

use std::convert::Infallible;
use std::fmt;
use std::str::FromStr;

use grammar::{Grammar, Whole};
use json_derive::Foreign;
use logos::Logos;
use newtype_derive::Parsed;

pub use detail::{Detail, DetailNumber, Project, PullDetails, PullNumber, Unprojected};

#[derive(Foreign, Parsed, Clone, Debug, Default, PartialEq, Eq)]
pub struct Cites(Vec<Cite>);

#[derive(Clone, Debug, PartialEq, Eq)]
struct Cite {
    detail: Detail,
    delivery: Delivery,
}

#[derive(strum::Display, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Delivery {
    #[strum(serialize = "")]
    Complete,
    #[strum(serialize = " (part)")]
    Partial,
}

#[derive(Logos, Clone, Debug, PartialEq, Eq)]
#[logos(skip "\n")]
enum Line {
    #[regex("[Ss]pec: [^\n]+", |line| Whole::known::<Word>(line.slice()).collect::<Cites>(), priority = 10, allow_greedy = true)]
    Spec(Cites),
    #[regex("[^\n]+", allow_greedy = true)]
    Other,
}

#[derive(Logos, Clone, Debug, PartialEq, Eq)]
#[logos(skip "[, ]+")]
enum Word {
    #[regex("[a-z0-9-]+#D[0-9]+", |word| Whole::spelled(word.slice()))]
    Detail(Detail),
    #[token("(part)")]
    Part,
}

impl Cites {
    pub fn details(&self) -> impl Iterator<Item = &Detail> {
        self.0.iter().map(|cite| &cite.detail)
    }

    pub fn completed(&self) -> impl Iterator<Item = &Detail> {
        self.0.iter().filter(|cite| cite.delivery == Delivery::Complete).map(|cite| &cite.detail)
    }
}

impl Grammar for Cites {
    type Unread = Infallible;

    fn parsed(text: &str) -> Result<Cites, Infallible> {
        text.parse()
    }
}

impl FromStr for Cites {
    type Err = Infallible;

    fn from_str(text: &str) -> Result<Cites, Infallible> {
        let lines = Whole::known(text).filter_map(|line| match line {
            Line::Spec(cites) => Some(cites),
            Line::Other => None,
        });
        Ok(lines.collect())
    }
}

impl FromIterator<Word> for Cites {
    fn from_iter<Listed: IntoIterator<Item = Word>>(listed: Listed) -> Cites {
        let words: Vec<Word> = listed.into_iter().collect();
        let following = words.iter().skip(1).map(Some).chain([None]);
        let cited = words.iter().zip(following).filter_map(|(word, next)| match (word, next) {
            (Word::Detail(detail), Some(Word::Part)) => {
                Some(Cite { detail: detail.clone(), delivery: Delivery::Partial })
            }
            (Word::Detail(detail), Some(Word::Detail(_)) | None) => {
                Some(Cite { detail: detail.clone(), delivery: Delivery::Complete })
            }
            (Word::Part, _) => None,
        });
        Cites(cited.collect())
    }
}

impl FromIterator<Cites> for Cites {
    fn from_iter<Several: IntoIterator<Item = Cites>>(several: Several) -> Cites {
        let every: Vec<Cite> = several.into_iter().flat_map(|cites| cites.0).collect();
        let once = every.iter().enumerate().filter_map(|(at, cite)| {
            let same = || every.iter().enumerate().filter(|(_, other)| other.detail == cite.detail);
            let first = same().next().filter(|(earliest, _)| *earliest == at);
            let delivery = first.and_then(|_first| same().map(|(_, other)| other.delivery).max())?;
            Some(Cite { detail: cite.detail.clone(), delivery })
        });
        Cites(once.collect())
    }
}

impl fmt::Display for Cites {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let shown: Vec<String> = self.0.iter().map(|cite| format!("{}{}", cite.detail, cite.delivery)).collect();
        write!(formatter, "spec: {}", shown.join(", "))
    }
}
