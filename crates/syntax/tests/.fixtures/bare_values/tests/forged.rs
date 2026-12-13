use std::process::ExitCode;

pub struct Checks;

impl Checks {
    pub fn succeeded() -> ExitCode {
        ExitCode::SUCCESS
    }

    pub fn forged() -> ExitCode {
        ExitCode::from(0)
    }
}
