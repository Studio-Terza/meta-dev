use file_ports::Text;
use quote::quote;

use crate::expansion::Expansion;
use crate::item::Item;
use crate::marks::{Marker, Settings, Worded};
use crate::refused::Refused;
use crate::typed::Typed;
use crate::written::Written;

#[derive(Debug)]
pub(crate) struct Ask;

#[derive(Debug)]
pub(crate) struct Protocol;

#[derive(Debug)]
pub(crate) struct Real;

#[derive(strum::Display, strum::VariantArray, Clone, Copy, Debug, PartialEq, Eq)]
enum Asking {
    Answer,
}

#[derive(strum::Display, strum::VariantArray, Clone, Copy, Debug, PartialEq, Eq)]
#[strum(serialize_all = "lowercase")]
enum Speaking {
    Name,
}

#[derive(Debug, thiserror::Error)]
enum Refusal {
    #[error("an op names its answer: #[ask(Answer = Type)]")]
    Unanswered,
    #[error("a protocol names the text format it parses or renders: #[protocol(name = \"...\")]")]
    Unnamed,
}

impl Expansion for Ask {
    fn expansion(item: Item) -> Result<Written, Refused> {
        let Item { name, own, marks, generic, .. } = item;
        let settings: Settings<Asking> = marks.read(Marker::Ask)?;
        let answer: Typed = settings.valued(Asking::Answer)?.ok_or_else(|| Refused::at(&name, Refusal::Unanswered))?;
        Ok(generic.implemented(&quote!(::port_core::Ask for #own), &quote!(type Answer = #answer;)))
    }
}

impl Expansion for Protocol {
    fn expansion(item: Item) -> Result<Written, Refused> {
        let Item { name, own, marks, generic, .. } = item;
        let settings: Settings<Speaking> = marks.read(Marker::Protocol)?;
        let spoken = settings.valued::<Worded>(Speaking::Name)?.filter(|said| Text::from(said) != Text::default());
        spoken.ok_or_else(|| Refused::at(&name, Refusal::Unnamed))?;
        Ok(generic.implemented(&quote!(::port_core::Protocol for #own), &quote!()))
    }
}

impl Expansion for Real {
    fn expansion(item: Item) -> Result<Written, Refused> {
        let Item { own, generic, .. } = item;
        Ok(generic.implemented(&quote!(::port_core::Real for #own), &quote!()))
    }
}
