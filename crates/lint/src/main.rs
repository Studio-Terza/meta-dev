#![deny(clippy::wildcard_enum_match_arm)]

use console_ports::{Answer, Exit, Process};
use design::{Agents, Built, Cli};
use dispatch_ports::SystemShell;
use file_ports::{Disk, Location};
use lint::{Lint, Root};
use sqlite_ports::SqliteOpener;
use timer_ports::SystemClock;

fn main() -> Exit {
    Process::tell(|arguments| {
        if let Some(lint) = Lint::asked(&arguments) {
            Answer::from(lint.run(&Disk, &Root::new(Location::default())).map(Answer::from))
        } else {
            let agents = Agents::new(SystemClock, SystemShell, Process, Disk, SqliteOpener::new(Disk));
            let built = Built::from(option_env!("DESIGN_HEAD").map(str::parse));
            let uttered = Cli::new(&Process, built).rooted(agents, arguments.into_iter());
            uttered.made(|shown, ended| Answer::from(ended.map(|_done| Answer::from(Exit::Clean))).showing(shown))
        }
    })
}
