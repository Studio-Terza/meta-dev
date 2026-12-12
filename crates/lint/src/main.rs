#![deny(clippy::wildcard_enum_match_arm)]

use std::process::ExitCode;

use console_ports::{Answer, Process, Shown};
use design::{Agents, Built, Cli};
use dispatch_ports::SystemShell;
use file_ports::{Disk, Location};
use lint::{Lint, Root};
use machine::{Crew, Unstored};
use port_core::Run;
use sqlite_ports::SqliteOpener;
use timer_ports::SystemClock;

fn main() -> ExitCode {
    Process::stream(|arguments, out, err| {
        if let Some(lint) = Lint::asked(&arguments) {
            let run = Run::root();
            let (wall, programs, said) = (run.port(SystemClock), run.port(SystemShell), run.port(Process));
            let unstored = run.port(Unstored);
            let crew = Crew::new(&wall, &programs, &said, &Disk, &unstored);
            let played = crew.played(|tape| lint.played(Root::new(Location::default()), tape));
            ExitCode::from(lint.told(played.ended, out, err))
        } else {
            let agents = Agents::new(SystemClock, SystemShell, Process, Disk, SqliteOpener::new(Disk));
            let built = Built::from(option_env!("DESIGN_HEAD").map(str::parse));
            let uttered = Cli::new(&Process, built).rooted(agents, arguments.into_iter());
            let shown = AsRef::<Shown>::as_ref(&uttered).read().to_owned();
            Answer::reported(uttered.ended()).showing(shown).written(out, err)
        }
    })
}
