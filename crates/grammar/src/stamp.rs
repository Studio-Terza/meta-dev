use derive::Foreign;
use logos::Logos;

use crate::day::Lexeme as Dated;
use crate::{Grammar, Whole};

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Clock {
    #[regex(r"T[0-9]{2}:[0-9]{2}(:[0-9]{2}(\.[0-9]+)?)?(Z|[+-][0-9]{2}:?[0-9]{2})?")]
    Time,
}

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Hex {
    #[regex("[0-9a-f]{8}")]
    Head,
}

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Groups {
    #[regex("(-[0-9a-f]+)+")]
    Tail,
}

#[derive(Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stamp<'text> {
    pub day: &'text str,
}

#[derive(Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Short<'text> {
    pub head: &'text str,
}

impl<'text> Grammar<'text> for Stamp<'text> {
    fn read(text: &'text str) -> Option<Stamp<'text>> {
        let prefixed = Whole::prefixed::<Dated>(text)?;
        let timed = prefixed.rest.is_empty() || Whole::exactly::<Clock, 1>(prefixed.rest).is_some();
        let day = text.get(..text.len().checked_sub(prefixed.rest.len())?)?;
        timed.then_some(Stamp { day })
    }
}

impl<'text> Grammar<'text> for Short<'text> {
    fn read(text: &'text str) -> Option<Short<'text>> {
        let prefixed = Whole::prefixed::<Hex>(text)?;
        let grouped = prefixed.rest.is_empty() || Whole::exactly::<Groups, 1>(prefixed.rest).is_some();
        let head = text.get(..text.len().checked_sub(prefixed.rest.len())?)?;
        grouped.then_some(Short { head })
    }
}
