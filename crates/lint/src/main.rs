#![deny(clippy::wildcard_enum_match_arm)]

use std::process::ExitCode;

use console_ports::Process;
use design::{Agents, Built, Cli};
use dispatch_ports::SystemShell;
use file_ports::Disk;
use lint::{Lint, Verdict};
use port_core::Run;
use sqlite_ports::SqliteOpener;
use timer_ports::SystemClock;

fn main() -> ExitCode {
    Process::stream(|arguments, out, err| {
        if let Some(lint) = Lint::asked(&arguments) {
            let run = Run::root();
            match lint.run(&Disk, &run.port(SystemShell), out, err) {
                Verdict::Clean => ExitCode::SUCCESS,
                Verdict::Violations | Verdict::Refused => ExitCode::FAILURE,
            }
        } else {
            let agents = Agents::new(SystemClock, SystemShell, Process, Disk, SqliteOpener::new(Disk));
            let built = Built::from(option_env!("DESIGN_HEAD").map(str::parse));
            Cli::new(&Process, built).rooted(agents, arguments.into_iter()).answered().written(out, err)
        }
    })
}
