use json_derive::Foreign;
use json_ports::Grammar;
use number_ports::{Ordinal, Unnumbered};

#[derive(Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Started {
    pid: Ordinal,
}

impl Started {
    #[must_use]
    pub fn shown(self) -> String {
        self.pid.to_string()
    }
}

impl Grammar<'_> for Started {
    type Unread = Unnumbered;

    fn parsed(printed: &str) -> Result<Started, Unnumbered> {
        printed.parse().map(|pid| Started { pid })
    }
}
