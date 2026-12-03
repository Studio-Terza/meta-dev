use std::io::Write;
use std::process::{Command, ExitCode, Stdio};

use console_ports::Shown;
use file_ports::Location;
use golden_recorder::{Record, Records};
use test_failure::{Failed, Passed};

#[test]
fn a_recorded_golden_is_written_where_its_record_says() -> Result<ExitCode, Failed> {
    let record = Record::new(&Location::from("goldens/g.txt"), &Shown::said("shown\n"));
    let marked = record.marked()?;
    let output = Shown::said(format_args!("running 1 test\nError: {}\nnoise\n", marked.read()));
    Passed::equal(&Records::heard(&output)?, &Records::from(vec![record]))
}

#[test]
fn the_recorder_says_how_many_goldens_it_heard() -> Result<ExitCode, Failed> {
    let mut child =
        Command::new(env!("CARGO_BIN_EXE_golden-recorder")).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
    child.stdin.take().ok_or("the recorder takes input")?.write_all(b"running 1 test\nok\n")?;
    let output = child.wait_with_output()?;
    Passed::equal(
        &(output.status.success(), String::from_utf8(output.stdout)?),
        &(true, "recorded 0 goldens\n".to_owned()),
    )
}
