use std::io;
use std::process::ExitCode;

#[test]
fn forged() -> Result<ExitCode, io::Error> {
    Ok(ExitCode::SUCCESS)
}

#[test]
fn zeroed() -> Result<ExitCode, io::Error> {
    Ok(ExitCode::from(0))
}

#[test]
fn failing() -> Result<ExitCode, io::Error> {
    Ok(ExitCode::from(1))
}
