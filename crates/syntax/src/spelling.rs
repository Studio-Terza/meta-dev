use std::str::FromStr;

use syn::{Path, Token, parse_str};

use crate::finding::Line;
use crate::named::Named;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Rooting {
    Global,
    Relative,
}

#[derive(Clone, Debug)]
pub(crate) struct Spelling {
    pub names: Vec<Named>,
    pub rooting: Rooting,
    pub line: Line,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("not a path")]
pub(crate) struct Unspelled;

impl From<Option<Token![::]>> for Rooting {
    fn from(leading: Option<Token![::]>) -> Rooting {
        leading.map_or(Rooting::Relative, |_global| Rooting::Global)
    }
}

impl From<&Path> for Spelling {
    fn from(path: &Path) -> Spelling {
        Spelling {
            names: path.segments.iter().map(|segment| Named::from(&segment.ident)).collect(),
            rooting: Rooting::from(path.leading_colon),
            line: Line::of(path),
        }
    }
}

impl FromStr for Spelling {
    type Err = Unspelled;

    fn from_str(written: &str) -> Result<Spelling, Unspelled> {
        parse_str::<Path>(written).map(|path| Spelling::from(&path)).map_err(|_unparsed| Unspelled)
    }
}

impl Spelling {
    pub(crate) fn last(&self) -> Option<&Named> {
        self.names.last()
    }
}
