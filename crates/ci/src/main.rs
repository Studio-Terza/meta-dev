use std::io;
use std::process::ExitCode;

use ci::Cli;
use console_ports::Process;
use machine::{Crew, Unstored};

fn main() -> io::Result<ExitCode> {
    Process::tell(|arguments| Cli::answer(arguments, &Crew::new(Unstored)))
}
