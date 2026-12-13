#![deny(clippy::wildcard_enum_match_arm)]

use file_ports::Location;
use gh_ports::CommitSha;
use machine_derive::Request;

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = "cargo",
    words("install", "--path", package.display(), "--locked", "--force", "--config", format!("env.DESIGN_HEAD=\"{head}\"")),
    timeout = 1200,
    answer = ran,
)]
pub struct Install {
    pub package: Location,
    pub head: CommitSha,
    pub directory: Location,
}
