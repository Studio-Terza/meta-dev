use file_ports::Text;
use json_derive::Foreign;
use logos::Logos;

use crate::day::Lexeme as Dated;
use crate::{Grammar, Prefixed, Unread, Whole};

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Clock {
    #[regex(r"T[0-9]{2}:[0-9]{2}(:[0-9]{2}(\.[0-9]+)?)?(Z|[+-][0-9]{2}:?[0-9]{2})?")]
    Time,
}

#[derive(Logos, Clone, Debug, PartialEq, Eq)]
enum Hex {
    #[regex("[0-9a-f]{8}", |lexer| Text::from(lexer.slice()))]
    Head(Text),
}

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Groups {
    #[regex("(-[0-9a-f]+)+")]
    Tail,
}

#[derive(Foreign, Clone, Debug, PartialEq, Eq)]
pub struct Stamp {
    pub day: Text,
}

#[derive(Foreign, Clone, Debug, PartialEq, Eq)]
pub struct Short {
    pub head: Text,
}

impl Grammar for Stamp {
    type Unread = Unread;

    fn parsed(text: &Text) -> Result<Stamp, Unread> {
        let Prefixed { token: Dated::Day(day), rest } = Whole::prefixed(text).ok_or(Unread)?;
        let timed = rest == Text::default() || Whole::exactly::<Clock, 1>(&rest).is_some();
        timed.then_some(Stamp { day }).ok_or(Unread)
    }
}

impl Grammar for Short {
    type Unread = Unread;

    fn parsed(text: &Text) -> Result<Short, Unread> {
        let Prefixed { token: Hex::Head(head), rest } = Whole::prefixed(text).ok_or(Unread)?;
        let grouped = rest == Text::default() || Whole::exactly::<Groups, 1>(&rest).is_some();
        grouped.then_some(Short { head }).ok_or(Unread)
    }
}
