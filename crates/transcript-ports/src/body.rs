use grammar::prose::{Length, Prose};
use newtype::{Checked, Passed};
use newtype_derive::{Arbitrary, CheckedDeserialize, Display, Newtype, Serialize};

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

    fn checked(text: &Self::Inner) -> Result<Passed, Malformed> {
        u32::try_from(text.len()).map_err(|_oversized| Malformed::Oversized)?;
        text.chars().find(|letter| *letter == '\0').map_or(Ok(Passed), |_nul| Err(Malformed::Nul))
    }
}

impl Body {
    const SHORT: usize = 8;

    pub fn joined(&self, after: &Body) -> Result<Body, Malformed> {
        Body::try_new(format!("{self} {after}"))
    }

    pub fn answered(&self, lead: Option<&Body>) -> Result<Option<Body>, Malformed> {
        let sentence = match Prose::from(self.0.as_str()).length(Body::SHORT) {
            Length::Short => lead.and_then(|said| Prose::from(said.0.as_str()).made(String::from)),
            Length::Long => None,
        };
        sentence.map(Body::try_new).transpose()
    }
}

impl Body {
    #[must_use]
    pub fn read(&self) -> &str {
        &self.0
    }
}
