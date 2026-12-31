#![deny(clippy::wildcard_enum_match_arm)]

mod day;
mod stream_schema;

pub use day::{Day, Undated};
pub use stream_schema::StreamSchema;
