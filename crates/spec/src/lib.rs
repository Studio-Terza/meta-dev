#![deny(clippy::wildcard_enum_match_arm)]

mod edit;
mod ignored;
mod message;
mod names;
mod spec;
mod typed;

pub use edit::{Edit, Misread};
pub use typed::Typed;
