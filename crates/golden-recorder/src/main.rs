use std::process::ExitCode;

use console_ports::{Answer, Environment, Process, Shown};
use file_ports::Disk;
use golden_recorder::Records;
use newtype::Wrapping;

fn main() -> ExitCode {
    Process::tell(|_arguments| {
        let heard = Process.input().map_err(Shown::said);
        let records = heard.and_then(|output| Records::heard(&Shown::said(output.into_inner())).map_err(Shown::said));
        let written = records.and_then(|read| read.written(&Disk).map_err(Shown::said));
        Answer::answered(
            written.map(|count| Answer::new(ExitCode::SUCCESS).showing(format_args!("recorded {count} goldens\n"))),
        )
    })
}
