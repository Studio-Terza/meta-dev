use json_derive::Ours;

#[derive(
    strum::Display,
    strum::EnumString,
    strum::VariantArray,
    serde::Serialize,
    Ours,
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
)]
#[strum(serialize_all = "kebab-case")]
pub enum HookEvent {
    Stop,
    PreToolUse,
    PostToolUse,
}
