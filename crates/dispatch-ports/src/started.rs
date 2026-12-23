use file_ports::Text;
use json_derive::Foreign;
use json_ports::Grammar;
use number_ports::{Ordinal, Unnumbered};

#[derive(Foreign, derive_more::Display, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Started {
    pid: Ordinal,
}

impl Grammar for Started {
    type Unread = Unnumbered;

    fn parsed(printed: &Text) -> Result<Started, Unnumbered> {
        printed.as_ref().parse().map(|pid| Started { pid })
    }
}
