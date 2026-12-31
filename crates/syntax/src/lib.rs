mod braces;
mod failure;
mod file;
mod ignored;
mod lint;
mod lints;
mod metadata;
mod typed;
mod words;

use std::collections::BTreeMap;
use std::fmt;

use file_ports::{Location, Text};

pub use failure::Failure;
use file::File;
use lints::Told;
pub use metadata::Metadata;

#[derive(Debug)]
pub struct Judged(Vec<Told>);

impl Judged {
    pub fn of(metadata: &Metadata, sources: &BTreeMap<Location, Text>) -> Result<Judged, Failure> {
        let read = sources.iter().map(|(path, text)| metadata.file(path, text));
        let files = read.collect::<Result<Vec<File<'_>>, Failure>>()?;
        Ok(Judged(Told::all(metadata, &files)))
    }
}

impl fmt::Display for Judged {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0.iter().map(ToString::to_string).collect::<String>())
    }
}
