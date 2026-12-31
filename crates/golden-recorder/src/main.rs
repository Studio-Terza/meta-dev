use std::process::ExitCode;

use console_ports::{Answer, Environment, Process, Shown};
use file_ports::Disk;
use golden_recorder::Records;

fn main() -> ExitCode {
    Process::tell(|_arguments| {
        let heard = Process.input().map_err(|unheard| unheard.to_string());
        let records = heard.and_then(|output| output.parsed::<Records>().map_err(|unread| unread.to_string()));
        let written = records.and_then(|read| read.written(&Disk).map_err(|unwritten| unwritten.to_string()));
        Answer::reported(written.map(|count| Shown::said(format_args!("recorded {count} goldens\n"))))
    })
}
