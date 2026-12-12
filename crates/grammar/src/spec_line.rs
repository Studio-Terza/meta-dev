use std::fmt;

use json_derive::Foreign;
use logos::Logos;

use crate::detail::Cited;
use crate::{Grammar, Prefixed, Unread, Whole};

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Head {
    #[token("spec: ")]
    #[token("Spec: ")]
    Spec,
}

#[derive(Foreign, Clone, Debug, PartialEq, Eq)]
pub struct SpecLine<'text> {
    cited: Vec<Cited<'text>>,
}

impl<'text> Grammar<'text> for SpecLine<'text> {
    type Unread = Unread;

    fn parsed(text: &'text str) -> Result<SpecLine<'text>, Unread> {
        let Prefixed { token: Head::Spec, rest }: Prefixed<'text, Head> = Whole::prefixed(text).ok_or(Unread)?;
        Ok(SpecLine { cited: Cited::each(rest) })
    }
}

impl<'text> SpecLine<'text> {
    #[must_use]
    pub fn new(cited: Vec<Cited<'text>>) -> SpecLine<'text> {
        SpecLine { cited }
    }

    #[must_use]
    pub fn cited(&self) -> &[Cited<'text>] {
        &self.cited
    }
}

impl fmt::Display for SpecLine<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let shown: Vec<String> = self
            .cited
            .iter()
            .enumerate()
            .map(|(at, cited)| {
                let comma = if at == 0 { "" } else { ", " };
                format!("{comma}{cited}{}", cited.delivery())
            })
            .collect();
        write!(formatter, "spec: {}", shown.concat())
    }
}
