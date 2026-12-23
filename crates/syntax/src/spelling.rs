use claims::{Known, Line, Named, Writing};
use syn::{Path, Token};

use crate::lined::Lined;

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

#[derive(Clone, Debug)]
pub(crate) struct Reached {
    pub names: Vec<Named>,
    pub writing: Writing,
}

impl From<Option<Token![::]>> for Rooting {
    fn from(leading: Option<Token![::]>) -> Rooting {
        leading.map_or(Rooting::Relative, |_global| Rooting::Global)
    }
}

impl From<&Path> for Spelling {
    fn from(path: &Path) -> Spelling {
        Spelling {
            names: path.segments.iter().map(|segment| Named::told(&segment.ident)).collect(),
            rooting: Rooting::from(path.leading_colon),
            line: path.line(),
        }
    }
}

impl Spelling {
    pub(crate) fn last(&self) -> Option<&Named> {
        self.names.last()
    }

    pub(crate) fn reached(&self, from: &[Named]) -> Option<Reached> {
        let segments = &self.names;
        let above = |named: &&Named| named.known() == Some(Known::Super);
        match (self.rooting, segments.split_first()) {
            (Rooting::Global, _) => Some(Reached { names: segments.clone(), writing: Writing::Global }),
            (Rooting::Relative, None) => None,
            (Rooting::Relative, Some((first, rest))) => match first.known() {
                Some(Known::Crate) => Some(Reached { names: rest.to_vec(), writing: Writing::Rooted }),
                Some(Known::Own) => {
                    Some(Reached { names: from.iter().chain(rest).cloned().collect(), writing: Writing::Rooted })
                }
                Some(Known::Super) => {
                    let climbed = segments.iter().take_while(above).count();
                    from.len().checked_sub(climbed).map(|kept| {
                        let base = from.iter().take(kept);
                        let names = base.chain(segments.iter().skip(climbed)).cloned().collect();
                        Reached { names, writing: Writing::Rooted }
                    })
                }
                _named => Some(Reached { names: segments.clone(), writing: Writing::Below }),
            },
        }
    }
}
