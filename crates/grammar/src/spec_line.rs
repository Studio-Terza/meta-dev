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

#[derive(Foreign, derive_more::Display, Clone, Debug, PartialEq, Eq)]
#[display("spec: {}", cited.iter().map(Cited::to_string).collect::<Vec<String>>().join(", "))]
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
