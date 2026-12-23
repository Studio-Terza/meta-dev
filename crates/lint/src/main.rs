#![deny(clippy::wildcard_enum_match_arm)]

use console_ports::{Answer, Exit, Process};
use design::{Agents, Built, Cli};
use dispatch_ports::SystemShell;
use file_ports::{Disk, Location};
use lint::{Lint, Root, Verdict};
use sqlite_ports::SqliteOpener;
use timer_ports::SystemClock;

fn main() -> Exit {
    Process::stream(|arguments, out, err| {
        if let Some(lint) = Lint::asked(&arguments) {
            match lint.run(&Disk, &Root::new(Location::default()), out, err) {
                Verdict::Clean => Exit::Clean,
                Verdict::Violations | Verdict::Refused => Exit::Failed,
            }
        } else {
            let agents = Agents::new(SystemClock, SystemShell, Process, Disk, SqliteOpener::new(Disk));
            let built = Built::from(option_env!("DESIGN_HEAD").map(str::parse));
            let uttered = Cli::new(&Process, built).rooted(agents, arguments.into_iter());
            let answered = uttered.made(|shown, ended| Answer::reported(ended).showing(shown.read()));
            answered.written(out, err).made(|_shown, _complaint, code| code)
        }
    })
}
