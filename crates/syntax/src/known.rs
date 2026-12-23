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
    #[strum(serialize = "self")]
    Own,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Role {
    Testing,
    Expanding,
    Deriving,
    Conditional,
}

impl Known {
    pub(crate) fn word(word: &Ident) -> Option<Known> {
        word.to_string().parse().ignoring(Ignored::Unknown)
    }

    pub(crate) fn of(path: &Path) -> Option<Known> {
        path.segments.last().and_then(|segment| Known::word(&segment.ident))
    }

    pub(crate) fn only(self, wanted: Known) -> Option<Known> {
        Some(self).filter(|known| *known == wanted)
    }

    pub(crate) fn role(self) -> Option<Role> {
        match self {
            Known::Test | Known::Rstest | Known::TestCase => Some(Role::Testing),
            Known::ProcMacro | Known::ProcMacroAttribute => Some(Role::Expanding),
            Known::ProcMacroDerive => Some(Role::Deriving),
            Known::Cfg | Known::CfgAttr => Some(Role::Conditional),
            _unmarked => None,
        }
    }
}
