use invariants::Ignoring;
use syn::{Ident, Path};

use crate::ignored::Ignored;

#[derive(strum::EnumString, strum::Display, Clone, Copy, Debug, PartialEq, Eq)]
#[strum(serialize_all = "snake_case")]
pub(crate) enum Known {
    All,
    Any,
    Cfg,
    CfgAttr,
    Derive,
    Doc,
    Feature,
    Hidden,
    MacroRules,
    Main,
    Name,
    Path,
    ProcMacro,
    ProcMacroAttribute,
    ProcMacroDerive,
    Program,
    Protocol,
    Request,
    Rstest,
    Statement,
    Test,
    TestCase,
}

impl Known {
    pub(crate) fn word(word: &Ident) -> Option<Known> {
        word.to_string().parse().ignoring(Ignored::Unknown)
    }

    pub(crate) fn sole(path: &Path) -> Option<Known> {
        path.get_ident().and_then(Known::word)
    }

    pub(crate) fn last(path: &Path) -> Option<Known> {
        path.segments.last().and_then(|segment| Known::word(&segment.ident))
    }

    pub(crate) fn only(self, wanted: Known) -> Option<Known> {
        Some(self).filter(|known| *known == wanted)
    }

    pub(crate) fn testing(self) -> Option<Known> {
        Some(self).filter(|known| matches!(known, Known::Test | Known::Rstest | Known::TestCase))
    }

    pub(crate) fn expanding(self) -> Option<Known> {
        Some(self).filter(|known| matches!(known, Known::ProcMacro | Known::ProcMacroAttribute))
    }

    pub(crate) fn freeing(self) -> Option<Known> {
        self.only(Known::Test).or_else(|| self.only(Known::ProcMacroDerive)).or_else(|| self.expanding())
    }

    pub(crate) fn conditional(self) -> Option<Known> {
        Some(self).filter(|known| matches!(known, Known::Cfg | Known::CfgAttr))
    }
}
