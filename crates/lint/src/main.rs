#![deny(clippy::wildcard_enum_match_arm)]

use std::io;
use std::process::ExitCode;

use console_ports::{Answer, Process};
use design::Cli;
use lint::{Failure, Lint};

fn main() -> io::Result<ExitCode> {
    Process::tell(|arguments| match Lint::asked(arguments) {
        Some(lint) => lint.run(),
        None => {
            let cli = Cli::parsed(&Process, arguments)?;
            let crew = cli.crew();
            Ok::<Answer, Failure>(Answer::from(cli.told(&crew)?))
        }
    })
}
