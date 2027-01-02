use std::str::FromStr;

use grammar::{Grammar, Spelt, Whole};
use json_derive::Shaped;
use logos::Logos;
use newtype_derive::{Display, Parsed, Serialize};
use store_derive::Column;

#[derive(Debug, thiserror::Error)]
#[error("message text holds a NUL character")]
pub struct Nul;

#[derive(Parsed, Column, Display, Shaped, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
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
    type Err = Nul;

    fn from_str(text: &str) -> Result<Body, Nul> {
        let nul = text.chars().find(|letter| *letter == '\0');
        nul.map_or_else(|| Ok(Body(text.to_owned())), |_nul| Err(Nul))
    }
}

impl Body {
    const SHORT: usize = 8;

    pub(crate) fn whole(pieces: impl Iterator<Item = Body>) -> Option<Body> {
        let said: Vec<String> = pieces.map(|piece| piece.0).collect();
        said.first()?;
        Some(Body(said.join(" ")))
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
    pub fn mentioning(&self, words: &str) -> Option<&Body> {
        self.0.contains(words).then_some(self)
    }
}
