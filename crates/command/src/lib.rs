#![deny(clippy::wildcard_enum_match_arm)]

mod refusal;
mod ruled;
mod spelled;
mod typed;

pub use refusal::Refusal;
pub use ruled::Ruled;
pub use typed::Typed;
