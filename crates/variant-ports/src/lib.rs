use std::fmt;

use strum::{EnumMessage, VariantArray};

pub trait Enumerated: Sized + 'static {
    const VARIANTS: &'static [Self];
}

pub trait Meaning {
    fn meaning(&self) -> impl fmt::Display;
}

impl<Listed: VariantArray> Enumerated for Listed {
    const VARIANTS: &'static [Listed] = <Listed as VariantArray>::VARIANTS;
}

impl<Message: EnumMessage> Meaning for Message {
    fn meaning(&self) -> impl fmt::Display {
        self.get_message().unwrap_or_default()
    }
}
