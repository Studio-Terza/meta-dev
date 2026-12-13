use json_derive::Foreign;
use logos::Logos;

use crate::day::Lexeme as Dated;
use crate::{Grammar, Unread, Whole};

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
    type Unread = Unread;

    fn parsed(text: &'text str) -> Result<Stamp<'text>, Unread> {
        let prefixed = Whole::prefixed::<Dated>(text).ok_or(Unread)?;
        let timed = prefixed.rest.is_empty() || Whole::exactly::<Clock, 1>(prefixed.rest).is_some();
        let day = text.get(..text.len().checked_sub(prefixed.rest.len()).ok_or(Unread)?).ok_or(Unread)?;
        timed.then_some(Stamp { day }).ok_or(Unread)
    }
}

impl<'text> Grammar<'text> for Short<'text> {
    type Unread = Unread;

    fn parsed(text: &'text str) -> Result<Short<'text>, Unread> {
        let prefixed = Whole::prefixed::<Hex>(text).ok_or(Unread)?;
        let grouped = prefixed.rest.is_empty() || Whole::exactly::<Groups, 1>(prefixed.rest).is_some();
        let head = text.get(..text.len().checked_sub(prefixed.rest.len()).ok_or(Unread)?).ok_or(Unread)?;
        grouped.then_some(Short { head }).ok_or(Unread)
    }
}
