use file_ports::{Files, Location, Text};
use proc_macro2::TokenStream;
use quote::ToTokens;

use crate::item::Item;
use crate::marks::{Marker, Worded};
use crate::refused::Refused;

#[derive(Debug)]
pub(crate) struct Filed(Text);

#[derive(Debug, thiserror::Error)]
enum Refusal {
    #[error("the type names the file it is written in: #[{0}(\"file\")]")]
    Unmarked(Marker),
}

impl Filed {
    pub(crate) fn read(item: &Item, marker: Marker, files: &impl Files, base: &Location) -> Result<Filed, Refused> {
        let named: Vec<Worded> = item.marks.read(marker)?;
        let relative = named.first().ok_or_else(|| Refused::at(&item.name, Refusal::Unmarked(marker)))?;
        let text = files.read_text(&base.join(&Text::from(relative)));
        text.map(Filed).map_err(|unread| Refused::at(relative, unread))
    }
}

impl ToTokens for Filed {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        self.0.as_ref().to_tokens(tokens);
    }
}
