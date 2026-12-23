use invariants::Ignoring;

use crate::ignored::Ignored;
use crate::named::Named;

#[derive(strum::EnumString, strum::Display, Clone, Copy, Debug, PartialEq, Eq)]
#[strum(serialize_all = "snake_case")]
pub(crate) enum Known {
    #[strum(serialize = "Ask")]
    Ask,
    Cfg,
    CfgAttr,
    #[strum(serialize = "crate")]
    Crate,
    Derive,
    Doc,
    Hidden,
    #[strum(serialize = "Self")]
    Itself,
    MacroExport,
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
    #[strum(serialize = "Real")]
    Real,
    Request,
    Rstest,
    #[strum(serialize = "Serve")]
    Serve,
    Statement,
    #[strum(serialize = "super")]
    Super,
    Test,
    TestCase,
}

impl Named {
    pub(crate) fn known(&self) -> Option<Known> {
        self.as_ref().parse().ignoring(Ignored::Unknown)
    }
}
