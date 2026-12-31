#![deny(clippy::wildcard_enum_match_arm)]

use std::process::ExitCode;

use console_ports::{Answer, Process};
use design::Cli;
use lint::{Lint, Verdict};

fn main() -> ExitCode {
    Process::stream(|arguments, out, err| {
        if let Some(lint) = Lint::asked(&arguments) {
            match lint.run(err) {
                Verdict::Clean => ExitCode::SUCCESS,
                Verdict::Refused => ExitCode::FAILURE,
            }
        } else {
            let told = Cli::parsed(&Process, &arguments).and_then(|cli| {
                let crew = cli.crew();
                cli.told(&crew)
            });
            Answer::reported(told).written(out, err)
        }
    })
}
