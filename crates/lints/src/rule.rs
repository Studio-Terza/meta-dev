use json_derive::Ours;

#[derive(
    strum::Display, serde::Deserialize, serde::Serialize, Ours, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord,
)]
#[serde(rename_all = "snake_case")]
pub enum Rule {
    #[strum(to_string = "comments are not allowed in this repository")]
    NoComments,
    #[strum(to_string = "free functions are not allowed; make them associated functions or methods")]
    NoFreeFns,
    #[strum(to_string = "lifetimes are named with a word, never a letter")]
    NamedLifetimes,
    #[strum(to_string = "control flow is an expression; every branch yields the value the function returns")]
    ExpressionFlow,
    #[strum(
        to_string = "no dyn: every type is known at compile time, so code takes a generic, returns impl Trait or names an enum instead of a trait object"
    )]
    NoDyn,
    #[strum(to_string = "every proc macro of ours is a trait derive, so the graph reads it as an impl edge")]
    DerivesOnly,
    #[strum(
        to_string = "no hidden types: a type stays in the compiler's view, never renamed by an alias; erasing to Any and carrying untyped data are banned paths in clippy.toml"
    )]
    HiddenTypes,
    #[strum(
        to_string = "the code is one build: nothing is conditional, hidden or relocated, and tests sit in the tests directory"
    )]
    OneBuild,
    #[strum(to_string = "no code is excused from a check: no attribute allows, expects or skips one")]
    NoExcuses,
    #[strum(to_string = "test budget")]
    TestBudget,
    #[strum(to_string = "a crate exports exactly what another crate uses")]
    PublicSurface,
    #[strum(
        to_string = "a port's real adapter is named, and its traits implemented in tests, only in a program's root, its own port crate's tests, and the contract tests of a real adapter built over it"
    )]
    RealAdapters,
    #[strum(to_string = "modules inside a crate never import each other in a cycle")]
    ModuleCycles,
    #[strum(to_string = "a port crate holds no more types over its boundary than in it")]
    CrateSplits,
    #[strum(
        to_string = "a trait a derive writes, or one with no fns and no consts, is implemented by its derive or in the crate that defines it"
    )]
    MarkerHomes,
    #[strum(
        to_string = "a port names every crate, program, std item and protocol it claims to own, and no other crate holds it"
    )]
    PortClaims,
    #[strum(to_string = "one edge between two nodes: a type has at most one method of each shape")]
    OneEdge,
    #[strum(
        to_string = "a type in an affordance says what was found or made: no bool, no Result<(), E> or string error, no Option<()> or Option of a failure, no tuple, no &mut Vec, no TryFrom a standard type"
    )]
    BareOutcomes,
    #[strum(
        to_string = "an edge that needs only a trait takes a generic: a parameter whose type offers only one trait's methods is bounded by that trait, when the bound names no type we do not own"
    )]
    TraitBoundParams,
    #[strum(
        to_string = "a primitive or foreign type appears only in a port crate, in the one constructor of its newtype"
    )]
    ForeignLeaves,
    #[strum(
        to_string = "a body holds a primitive only in a port, in its newtype's constructor or a function whose signature a foreign interface fixes; no constant or static stands anywhere"
    )]
    WrittenLeaves,
    #[strum(to_string = "no type spills its fields: no affordance of a type returns the type one of its fields holds")]
    NoSpills,
    #[strum(to_string = "a check parses: no affordance gives back the type it was given behind an Option or a Result")]
    ParsedValues,
    #[strum(to_string = "every Rust source is reached by a target, or is data a derive names and the build tracks")]
    UnreadSources,
    #[strum(to_string = "every lib and bin target opts out of test, doctest and bench")]
    TargetOptouts,
    #[strum(to_string = "a foreign crate named in code lives in exactly one port crate per stage, expansion or run")]
    PortModel,
}
