use file_ports::Text;
use invariants::Ignoring;
use json_derive::Foreign;
use logos::Logos;

use crate::detail::Cited;
use crate::{Grammar, Unlexed, Unread};

#[derive(Logos, Clone, Debug, PartialEq, Eq)]
enum Said {
    #[regex("Spec: [^\n]+", |lexer| lexer.slice().get(6..).map(Text::from), priority = 10, allow_greedy = true)]
    Spec(Text),
    #[regex("[^\n]+", allow_greedy = true)]
    Other,
    #[token("\n")]
    Break,
}

#[derive(Foreign, Clone, Debug, PartialEq, Eq)]
pub struct SpecTrailer(Text);

impl Grammar for SpecTrailer {
    type Unread = Unread;

    fn parsed(message: &Text) -> Result<SpecTrailer, Unread> {
        SpecTrailer::each(message).pop().ok_or(Unread)
    }
}

impl SpecTrailer {
    #[must_use]
    pub fn each(message: &Text) -> Vec<SpecTrailer> {
        Said::lexer(message.as_ref())
            .filter_map(|said| said.ignoring(Unlexed::NotThisGrammar))
            .filter_map(|said| match said {
                Said::Spec(value) => Some(SpecTrailer(value)),
                Said::Other | Said::Break => None,
            })
            .collect()
    }

    #[must_use]
    pub fn cited(&self) -> Vec<Cited> {
        Cited::each(&self.0)
    }
}
