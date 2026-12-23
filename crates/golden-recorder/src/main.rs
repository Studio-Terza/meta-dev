use console_ports::{Answer, Environment, Exit, Process, Shown};
use file_ports::Disk;
use golden_recorder::Records;

fn main() -> Exit {
    Process::tell(|_arguments| {
        let heard = Process.input().map_err(|unheard| unheard.to_string());
        let records =
            heard.and_then(|output| Records::heard(&Shown::said(&output)).map_err(|unread| unread.to_string()));
        let written = records.and_then(|read| read.written(&Disk).map_err(|unwritten| unwritten.to_string()));
        Answer::answered(
            written.map(|count| Answer::from(Exit::Clean).showing(format_args!("recorded {count} goldens\n"))),
        )
    })
}
