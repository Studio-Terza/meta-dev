use newtype_derive::Parsed;

#[derive(Parsed, strum::EnumString, strum::Display, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[strum(serialize_all = "snake_case")]
pub enum Known {
    Alloc,
    Allow,
    #[strum(serialize = "Ask")]
    Ask,
    Cfg,
    CfgAttr,
    Configured,
    Core,
    #[strum(serialize = "crate")]
    Crate,
    Derive,
    Doc,
    Embedded,
    Expect,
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
    Schema,
    #[strum(serialize = "Serve")]
    Serve,
    Skip,
    Statement,
    Std,
    #[strum(serialize = "super")]
    Super,
    Test,
    TestCase,
}
