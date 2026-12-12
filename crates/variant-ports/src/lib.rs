mod ignored;

use std::str::FromStr;

use invariants::Ignoring;
use strum::{EnumMessage, VariantArray};

use ignored::Ignored;

pub trait Enumerated: Sized + 'static {
    const VARIANTS: &'static [Self];
}

pub trait Meaning {
    fn meaning(&self) -> &'static str;
}

pub trait Named: FromStr<Err = strum::ParseError> + Sized {
    #[must_use]
    fn named(said: &str) -> Option<Self> {
        Self::from_str(said).ignoring(Ignored::Unnamed)
    }
}

impl<Spelled: FromStr<Err = strum::ParseError>> Named for Spelled {}

impl<Listed: VariantArray> Enumerated for Listed {
    const VARIANTS: &'static [Listed] = <Listed as VariantArray>::VARIANTS;
}

impl<Meant: EnumMessage> Meaning for Meant {
    fn meaning(&self) -> &'static str {
        self.get_message().unwrap_or_default()
    }
}
