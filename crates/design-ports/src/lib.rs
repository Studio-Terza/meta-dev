#![deny(clippy::wildcard_enum_match_arm)]

use port_core::Request;

#[derive(Request, Clone, Copy, Debug, PartialEq, Eq)]
#[request(program = "design", words("--workspace", ".", "hook", "--install"), answer = ran)]
pub struct HookInstall;
