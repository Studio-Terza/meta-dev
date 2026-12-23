use std::process::ExitCode;

use dispatch_derive::Built;
use dispatch_ports::{Built, Call, DispatchFailure, Lasting, Ran};
use file_ports::{Location, Text};

#[derive(Built)]
#[built("silent")]
struct Silent;

#[test]
fn a_type_marked_with_a_binary_of_its_own_package_runs_that_binary() -> Result<ExitCode, DispatchFailure> {
    let call = Call::new(Silent::built(), Vec::new(), Location::from("."), Lasting::Unbounded);
    assert_eq!(Silent.ran(call)?, Ran::Succeeded(Text::default()));
    Ok(ExitCode::SUCCESS)
}
