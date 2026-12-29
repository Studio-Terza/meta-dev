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
    package: Location,
    head: CommitSha,
    directory: Location,
}

impl Install {
    #[must_use]
    pub fn new(package: Location, head: CommitSha, directory: Location) -> Install {
        Install { package, head, directory }
    }
}
