#![deny(clippy::wildcard_enum_match_arm)]

use file_ports::Location;
use machine::Request;

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = "design", words("--workspace", ".", "hook", "--install"), timeout = 120, answer = ran)]
pub struct HookInstall {
    pub directory: Location,
}
