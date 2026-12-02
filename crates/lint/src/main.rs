#![deny(clippy::wildcard_enum_match_arm)]

use std::path::PathBuf;
use std::process::ExitCode;

use console_ports::{Answer, Process, Shown};
use design::{Agents, Cli};
use dispatch_ports::SystemShell;
use file_ports::Disk;
use lint::{Lint, Root};
use timer_ports::SystemClock;

fn main() -> ExitCode {
    Process::stream(|arguments, out, err| {
        if let Some(lint) = Lint::asked(&arguments) {
            ExitCode::from(lint.verdict(&Disk, &Root::new(PathBuf::new()), out, err))
        } else {
            let agents = Agents::new(SystemClock, SystemShell, Process);
            let uttered = Cli::new(&Process).rooted(agents, arguments.into_iter());
            let shown = AsRef::<Shown>::as_ref(&uttered).clone();
            Answer::reported(uttered.ended()).showing(shown).written(out, err)
        }
    })
}
