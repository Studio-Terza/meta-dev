use std::fmt;

use strum::{EnumMessage, VariantArray};

pub trait Enumerated: Sized {
    fn every() -> Vec<Self>;
}

pub trait Meaning {
    fn meaning(&self) -> impl fmt::Display;
}

impl<Listed: VariantArray + Clone> Enumerated for Listed {
    fn every() -> Vec<Listed> {
        Listed::VARIANTS.to_vec()
    }
}

impl<Message: EnumMessage> Meaning for Message {
    fn meaning(&self) -> impl fmt::Display {
        self.get_message().unwrap_or_default()
    }
}
