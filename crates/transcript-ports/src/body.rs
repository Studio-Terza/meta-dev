use grammar::prose::{Answered, Prose};
use newtype::{Arbitrary, Checked, CheckedDeserialize, Display, Newtype, Serialize};

#[derive(Debug, thiserror::Error)]
pub enum Malformed {
    #[error("message text holds a NUL character")]
    Nul,
    #[error("message text is longer than u32::MAX bytes")]
    Oversized,
}

#[derive(Newtype, Arbitrary, Display, CheckedDeserialize, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[newtype(checked)]
pub struct Body(String);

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

    pub fn answered(&self, lead: Option<&Body>) -> Result<Option<Body>, Malformed> {
        let short = Some(self).filter(|reply| Prose::from(reply.0.as_str()).words() < Body::SHORT);
        let sentence = short.and(lead).and_then(|said| Prose::from(said.0.as_str()).answered()).map(Answered::text);
        sentence.map(|answered| Body::try_new(String::from(answered))).transpose()
    }
}

impl Body {
    #[must_use]
    pub fn read(&self) -> &str {
        &self.0
    }
}
