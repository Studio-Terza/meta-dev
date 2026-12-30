use std::str::FromStr;

use file_ports::Location;
use grammar::shell::{Act, Directory, Reach, Unreadable};
use grammar::{Grammar, Spelt, Whole};
use json_derive::Shaped;
use json_ports::Text;
use logos::Logos;
use newtype_derive::{Arbitrary, Display, Parsed, Serialize};
use store_derive::Column;

use crate::TaskId;

#[derive(Debug, thiserror::Error)]
pub enum Malformed {
    #[error("message text holds a NUL character")]
    Nul,
    #[error("message text is longer than u32::MAX bytes")]
    Oversized,
}

#[derive(Parsed, Arbitrary, Column, Display, Shaped, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[newtype(checked)]
pub struct Body(String);

#[derive(Logos, json_derive::Foreign, Clone, Copy, Debug, PartialEq, Eq)]
enum Spaced {
    #[regex(r"[^\p{White_Space}]+", allow_greedy = true)]
    Word,
    #[regex(r"\p{White_Space}+")]
    Blank,
}

#[derive(Logos, json_derive::Foreign, Clone, Copy, Debug, PartialEq, Eq)]
#[logos(subpattern open = r"([^\p{White_Space}]*[^\p{White_Space}.!?][\p{White_Space}&&[^\n]]+)*")]
enum Sentence<'text> {
    #[regex(r"(?&open)[^\p{White_Space}]*\?", |sentence| sentence.slice(), allow_greedy = true)]
    Asked(&'text str),
    #[regex(r"(?&open)[^\p{White_Space}]*[^\p{White_Space}?]", |sentence| sentence.slice(), allow_greedy = true)]
    Stated(&'text str),
    #[regex(r"\p{White_Space}+")]
    Blank,
}

impl FromStr for Body {
    type Err = Malformed;

    fn from_str(text: &str) -> Result<Body, Malformed> {
        u32::try_from(text.len()).map_err(|_oversized| Malformed::Oversized)?;
        let nul = text.chars().find(|letter| *letter == '\0');
        nul.map_or_else(|| Ok(Body(text.to_owned())), |_nul| Err(Malformed::Nul))
    }
}

impl From<&Body> for Location {
    fn from(path: &Body) -> Location {
        Location::from(path.0.as_str())
    }
}

impl Body {
    const SHORT: usize = 8;

    pub fn joined(&self, after: &Body) -> Result<Body, Malformed> {
        format!("{self} {after}").parse()
    }

    #[must_use]
    pub fn answered(&self, lead: Option<&Body>) -> Option<Body> {
        let words = Spaced::known(&self.0).into_iter().filter(|spaced| *spaced == Spaced::Word).count();
        let said = lead.filter(|_lead| words < Body::SHORT)?;
        let sentences = Whole::known(&said.0).into_iter().filter_map(|sentence| match sentence {
            Sentence::Asked(asked) => Some((true, asked)),
            Sentence::Stated(stated) => Some((false, stated)),
            Sentence::Blank => None,
        });
        sentences.max_by_key(|(asks, _sentence)| *asks).map(|(_asks, sentence)| Body(sentence.to_owned()))
    }
}

impl Body {
    #[must_use]
    pub fn read<Held: Grammar>(&self) -> Option<Held> {
        Held::spelled(&self.0)
    }

    #[must_use]
    pub fn noticed(&self) -> Option<TaskId> {
        TaskId::noticed(&self.0)
    }

    #[must_use]
    pub fn opening(&self) -> Option<Text> {
        let Ok(line) = Text::first(&self.0)?;
        Some(line)
    }

    pub fn acts(&self, reach: Reach) -> Result<Vec<Act>, Unreadable> {
        Act::read(&self.0, reach)
    }

    pub fn directory(&self, reach: Reach) -> Result<Directory, Unreadable> {
        Directory::after(&self.0, reach)
    }

    #[must_use]
    pub fn mentioning(&self, words: &str) -> Option<&Body> {
        self.0.contains(words).then_some(self)
    }
}
