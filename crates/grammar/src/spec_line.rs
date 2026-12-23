use file_ports::Text;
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
pub struct SpecLine {
    cited: Vec<Cited>,
}

impl Grammar for SpecLine {
    type Unread = Unread;

    fn parsed(text: &Text) -> Result<SpecLine, Unread> {
        let Prefixed { token: Head::Spec, rest } = Whole::prefixed(text).ok_or(Unread)?;
        Ok(SpecLine { cited: Cited::each(&rest) })
    }
}

impl SpecLine {
    #[must_use]
    pub fn new(cited: Vec<Cited>) -> SpecLine {
        SpecLine { cited }
    }

    #[must_use]
    pub fn cited(&self) -> &[Cited] {
        &self.cited
    }
}
