#![deny(clippy::wildcard_enum_match_arm)]

use file_ports::Location;
use machine::Request;

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = "cargo",
    words("install", "--path", package.display(), "--locked", "--force"),
    timeout = 1200,
    answer = ran,
)]
pub struct Install {
    pub package: Location,
    pub directory: Location,
}
