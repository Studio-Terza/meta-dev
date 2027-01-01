mod braces;
mod failure;
mod file;
mod ignored;
mod lint;
mod lints;
mod metadata;
mod typed;
mod unused;
mod uses;
mod words;

use std::fmt;

pub use failure::Failure;
pub use file::File;
use lints::Told;
pub use metadata::Metadata;
pub use uses::Uses;

#[derive(Debug)]
pub struct Judged(Vec<Told>);

impl Judged {
    #[must_use]
    pub fn of(metadata: &Metadata, files: &[File<'_>], uses: Option<&Uses>) -> Judged {
        Judged(Told::all(metadata, files, uses))
    }
}

impl fmt::Display for Judged {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0.iter().map(ToString::to_string).collect::<String>())
    }
}
