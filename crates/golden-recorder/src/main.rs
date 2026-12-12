use std::process::ExitCode;

use console_ports::{Answer, Environment, Process, Shown};
use dispatch_ports::SystemShell;
use file_ports::Disk;
use golden_recorder::Records;
use machine::{Crew, Driven, Unstored};
use newtype::Wrapping;
use port_core::Run;
use timer_ports::SystemClock;

fn main() -> ExitCode {
    Process::tell(|_arguments| {
        let heard = Process.input().map_err(|unheard| unheard.to_string());
        let records = heard.and_then(|output| {
            Records::heard(&Shown::said(output.inner().clone())).map_err(|unread| unread.to_string())
        });
        let written = records.and_then(|read| {
            let run = Run::root();
            let (wall, programs, said) = (run.port(SystemClock), run.port(SystemShell), run.port(Process));
            let unstored = run.port(Unstored);
            let crew = Crew::new(&wall, &programs, &said, &Disk, &unstored);
            let played = crew.played(|tape| read.asked().driven(tape));
            let ended = played.ended.ok_or_else(|| String::from("the goldens' writes went unanswered"))?;
            ended.map_err(|unwritten| unwritten.to_string())
        });
        Answer::answered(
            written.map(|count| Answer::new(ExitCode::SUCCESS).showing(format_args!("recorded {count} goldens\n"))),
        )
    })
}
