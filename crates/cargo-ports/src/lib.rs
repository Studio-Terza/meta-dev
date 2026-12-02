#![deny(clippy::wildcard_enum_match_arm)]

use std::path::PathBuf;

use port_core::Request;

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = "cargo", words("install", "--path", package.display(), "--locked", "--force"), answer = ran)]
pub struct Install {
    pub package: PathBuf,
}
