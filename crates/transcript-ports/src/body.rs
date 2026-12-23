use file_ports::{Joint, Text};
use grammar::prose::{Length, Prose};
use newtype::Checked;
use newtype_derive::{CheckedDeserialize, Display, Newtype, Serialize};
use number_ports::Count;
use toml_derive::Configured;
use toml_ports::{Configured, Unread};

#[derive(Debug, thiserror::Error)]
pub enum Malformed {
    #[error("message text holds a NUL character")]
    Nul,
    #[error("message text is longer than u32::MAX bytes")]
    Oversized,
    #[error("the length of an answering reply does not read as a count: {0}")]
    Unmeasured(#[from] Unread),
}

#[derive(Newtype, Display, CheckedDeserialize, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[newtype(checked)]
pub struct Body(Text);

#[derive(Configured, serde::Deserialize, Clone, Copy, Debug)]
#[configured("body.toml")]
struct Answering {
    long: Count,
}

impl Checked for Body {
    type Error = Malformed;

    fn checked(text: Text) -> Result<Body, Malformed> {
        let said = text.as_ref();
        u32::try_from(said.len()).map_err(|_oversized| Malformed::Oversized)?;
        if said.contains('\0') { Err(Malformed::Nul) } else { Ok(Body(text)) }
    }
}

impl Body {
    pub fn joined(&self, after: &Body) -> Result<Body, Malformed> {
        Body::try_new(Joint::Words.joining([self, after]))
    }

    pub fn answered(&self, lead: Option<&Body>) -> Result<Option<Body>, Malformed> {
        let sentence = match Prose::from(&self.0).length(Answering::configured()?.long) {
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
