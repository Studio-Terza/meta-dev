use file_ports::{Files, Location};

use crate::item::Item;
use crate::refused::Refused;
use crate::written::Written;

pub(crate) trait Expansion {
    fn expansion(item: Item) -> Result<Written, Refused>;
}

pub(crate) trait Embedding {
    fn embedding(item: Item, files: &impl Files, base: &Location) -> Result<Written, Refused>;
}
