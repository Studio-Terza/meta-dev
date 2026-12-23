#[derive(strum::EnumString, strum::Display, Clone, Copy, Debug, PartialEq, Eq)]
#[strum(serialize_all = "snake_case")]
pub enum Known {
    Alloc,
    #[strum(serialize = "Ask")]
    Ask,
    Cfg,
    CfgAttr,
    Core,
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
    Std,
    #[strum(serialize = "super")]
    Super,
    Test,
    TestCase,
}
