use std::fmt;
use std::sync::Arc;

use file_ports::{Location, Text};
use invariants::Ignoring;
use newtype_derive::Display;

use crate::ignored::Ignored;
use crate::known::Known;

#[derive(serde::Deserialize, Display, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(from = "Text")]
pub struct Named(Arc<Text>);

impl From<Text> for Named {
    fn from(said: Text) -> Named {
        Named(Arc::new(said))
    }
}

impl Named {
    #[must_use]
    pub fn told(said: &(impl fmt::Display + ?Sized)) -> Named {
        Named(Arc::new(Text::told(said)))
    }

    #[must_use]
    pub fn known(&self) -> Option<Known> {
        Text::as_ref(&self.0).parse().ignoring(Ignored::Unknown)
    }
}

impl From<&Named> for Location {
    fn from(named: &Named) -> Location {
        Location::from(&*named.0)
    }
}

impl From<&Named> for Text {
    fn from(named: &Named) -> Text {
        Text::clone(&named.0)
    }
}
