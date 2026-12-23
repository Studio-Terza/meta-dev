use std::str::FromStr;

use file_ports::Text;
use graph::Line;
use syn::visit::Visit;
use syn::{Error, File, parse_file};

use crate::lined::Lined;

#[derive(Debug)]
pub(crate) struct Parsed(File);

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{line}: {said}")]
pub(crate) struct Misread {
    line: Line,
    said: Text,
}

impl Parsed {
    pub(crate) fn walk<Visitor: for<'ast> Visit<'ast>>(&self, visitor: &mut Visitor) {
        visitor.visit_file(&self.0);
    }
}

impl FromStr for Parsed {
    type Err = Misread;

    fn from_str(text: &str) -> Result<Parsed, Misread> {
        parse_file(text).map(Parsed).map_err(Misread::from)
    }
}

impl From<Error> for Misread {
    fn from(source: Error) -> Misread {
        Misread { line: source.span().line(), said: Text::told(&source) }
    }
}
