use derive::Foreign;
use logos::Logos;

use crate::detail::Cited;
use crate::{Grammar, Prefixed, Whole};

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
    fn read(text: &'text str) -> Option<SpecLine<'text>> {
        let Prefixed { token: Head::Spec, rest }: Prefixed<'text, Head> = Whole::prefixed(text)?;
        Some(SpecLine { cited: Cited::each(rest) })
    }
}

impl<'text> SpecLine<'text> {
    #[must_use]
    pub fn cited(&self) -> &[Cited<'text>] {
        &self.cited
    }
}
