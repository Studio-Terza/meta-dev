use console_ports::{Answer, Environment, Exit, Process};
use file_ports::{Disk, FileFailure};
use golden_recorder::Records;

fn main() -> Exit {
    Process::tell(|_arguments| {
        let heard = Process.input().map_err(FileFailure::Failed);
        let recorded = heard.and_then(|output| Records::from(&output).written(&Disk));
        Answer::from(recorded.map(|count| Answer::from(Exit::Clean).showing(count)))
    })
}
