use std::process::ExitCode;

use console_ports::{Answer, Environment, Process, Shown};
use file_ports::Disk;
use golden_recorder::Records;
use newtype::Wrapping;

fn main() -> ExitCode {
    Process::tell(|_arguments| {
        let heard = Process.input().map_err(|unheard| unheard.to_string());
        let records = heard.and_then(|output| {
            Records::heard(&Shown::said(output.inner().clone())).map_err(|unread| unread.to_string())
        });
        let written = records.and_then(|read| read.written(&Disk).map_err(|unwritten| unwritten.to_string()));
        Answer::answered(
            written.map(|count| Answer::new(ExitCode::SUCCESS).showing(format_args!("recorded {count} goldens\n"))),
        )
    })
}
