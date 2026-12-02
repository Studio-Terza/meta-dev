#![deny(clippy::wildcard_enum_match_arm)]

use std::path::PathBuf;

use machine::Request;

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = "cargo",
    words("install", "--path", package.display(), "--locked", "--force"),
    timeout = 1200,
    answer = ran,
)]
pub struct Install {
    pub package: PathBuf,
    pub directory: PathBuf,
}
