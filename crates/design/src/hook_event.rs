use json_derive::Ours;
use logos::Logos;

#[derive(
    Logos,
    strum::Display,
    strum::IntoStaticStr,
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
    #[token("stop")]
    Stop,
    #[token("pre-tool-use")]
    PreToolUse,
    #[token("post-tool-use")]
    PostToolUse,
}
