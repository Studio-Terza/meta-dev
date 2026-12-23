use file_ports::Text;
use grammar::prose::{Length, Prose};
use newtype::{Checked, Passed};
use newtype_derive::{CheckedDeserialize, Display, Newtype, Serialize};
use number_ports::Count;

#[derive(Debug, thiserror::Error)]
pub enum Malformed {
    #[error("message text holds a NUL character")]
    Nul,
    #[error("message text is longer than u32::MAX bytes")]
    Oversized,
}

#[derive(Newtype, Display, CheckedDeserialize, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[newtype(checked)]
pub struct Body(Text);

impl Checked for Body {
    type Error = Malformed;

    fn checked(text: &Text) -> Result<Passed, Malformed> {
        let said = text.as_ref();
        u32::try_from(said.len()).map_err(|_oversized| Malformed::Oversized)?;
        said.chars().find(|letter| *letter == '\0').map_or(Ok(Passed), |_nul| Err(Malformed::Nul))
    }
}

impl Body {
    pub fn joined(&self, after: &Body) -> Result<Body, Malformed> {
        Body::try_new(Text::told(&format_args!("{self} {after}")))
    }

    pub fn answered(&self, lead: Option<&Body>) -> Result<Option<Body>, Malformed> {
        let sentence = match Prose::from(&self.0).length(Count::new(8)) {
            Length::Short => lead.and_then(|said| Prose::from(&said.0).made(Text::clone)),
            Length::Long => None,
        };
        sentence.map(Body::try_new).transpose()
    }

    #[must_use]
    pub fn excerpt(&self, quoted: &Body) -> Option<Body> {
        let passage = quoted.0.as_ref();
        (!passage.is_empty() && self.0.as_ref().contains(passage)).then(|| quoted.clone())
    }

    pub fn said<Held>(&self, built: impl FnOnce(&Text) -> Held) -> Held {
        built(&self.0)
    }
}
