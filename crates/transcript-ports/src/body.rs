use grammar::{Grammar, Whole};
use json_derive::Shaped;
use logos::Logos;
use newtype::{Checked, Guarded};
use newtype_derive::{Arbitrary, CheckedDeserialize, Display, Newtype, Serialize};
use store_derive::Column;

#[derive(Debug, thiserror::Error)]
pub enum Malformed {
    #[error("message text holds a NUL character")]
    Nul,
    #[error("message text is longer than u32::MAX bytes")]
    Oversized,
}

#[derive(
    Newtype,
    Arbitrary,
    Column,
    Display,
    CheckedDeserialize,
    Shaped,
    Serialize,
    Clone,
    Debug,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
)]
#[newtype(checked)]
pub struct Body(String);

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Spaced {
    #[regex(r"[^\p{White_Space}]+", allow_greedy = true)]
    Word,
    #[regex(r"\p{White_Space}+")]
    Blank,
}

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
#[logos(subpattern open = r"([^\p{White_Space}]*[^\p{White_Space}.!?][\p{White_Space}&&[^\n]]+)*")]
enum Sentence<'text> {
    #[regex(r"(?&open)[^\p{White_Space}]*\?", |sentence| sentence.slice(), allow_greedy = true)]
    Asked(&'text str),
    #[regex(r"(?&open)[^\p{White_Space}]*[^\p{White_Space}?]", |sentence| sentence.slice(), allow_greedy = true)]
    Stated(&'text str),
    #[regex(r"\p{White_Space}+")]
    Blank,
}

impl Checked for Body {
    type Error = Malformed;

    fn checked(text: &String) -> Result<&String, Malformed> {
        u32::try_from(text.len()).map_err(|_oversized| Malformed::Oversized)?;
        text.chars().find(|letter| *letter == '\0').map_or(Ok(text), |_nul| Err(Malformed::Nul))
    }
}

impl Body {
    const SHORT: usize = 8;

    pub fn joined(&self, after: &Body) -> Result<Body, Malformed> {
        Body::try_new(format!("{self} {after}"))
    }

    #[must_use]
    pub fn answered(&self, lead: Option<&Body>) -> Option<Body> {
        let words = Whole::known::<Spaced>(&self.0).filter(|spaced| *spaced == Spaced::Word).count();
        let said = lead.filter(|_lead| words < Body::SHORT)?;
        let sentences = Whole::known(&said.0).filter_map(|sentence| match sentence {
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
        Held::read(&self.0)
    }

    #[must_use]
    pub fn mentioning(&self, words: &str) -> Option<&Body> {
        self.0.contains(words).then_some(self)
    }
}
