use std::io;
use std::process::ExitCode;

use console_ports::{Answer, Environment, Process, Shown};
use file_ports::{Disk, FileFailure};
use golden_recorder::Records;
use json_ports::JsonFailure;

#[derive(Debug, thiserror::Error)]
#[error(transparent)]
enum Failure {
    Unheard(#[from] io::Error),
    Unread(#[from] JsonFailure),
    Unwritten(#[from] FileFailure),
}

fn main() -> io::Result<ExitCode> {
    Process::tell(|_arguments| {
        let count = Process.input()?.parsed::<Records>()?.written(&Disk)?;
        Ok::<Answer, Failure>(Answer::from(Shown::said(format_args!("recorded {count} goldens\n"))))
    })
}
