use strum::{EnumMessage, VariantArray};

pub trait Enumerated: Sized + 'static {
    const VARIANTS: &'static [Self];
}

pub trait Meaning {
    fn meaning(&self) -> &'static str;
}

impl<Listed: VariantArray> Enumerated for Listed {
    const VARIANTS: &'static [Listed] = <Listed as VariantArray>::VARIANTS;
}

impl<Meant: EnumMessage> Meaning for Meant {
    fn meaning(&self) -> &'static str {
        self.get_message().unwrap_or_default()
    }
}
