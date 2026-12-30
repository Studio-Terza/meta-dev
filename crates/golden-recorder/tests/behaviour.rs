use std::io::Write;
use std::process::{Command, ExitCode, Stdio};

use console_ports::Shown;
use file_ports::{Disk, Files, Location};
use golden_recorder::{Record, Records};
use test_failure::{Failed, Passed};

#[test]
fn a_test_run_s_output_reads_back_as_the_records_it_printed() -> Result<ExitCode, Failed> {
    let record = Record::new(&Location::from("goldens/g.txt"), &Shown::said("shown\n"));
    let output = format!("running 1 test\nError: {record}\nnoise\n");
    Passed::equal(&output.parse::<Records>()?, &Records::from(vec![record]))
}

#[test]
fn the_recorder_writes_each_golden_where_its_record_says_and_says_how_many_it_heard() -> Result<ExitCode, Failed> {
    let scratch = tempfile::tempdir()?;
    let golden = Location::from(scratch.path()).join("g.txt");
    let record = Record::new(&golden, &Shown::said("shown\n"));
    let mut child =
        Command::new(env!("CARGO_BIN_EXE_golden-recorder")).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
    child.stdin.take().ok_or("the recorder takes input")?.write_all(format!("Error: {record}\n").as_bytes())?;
    let output = child.wait_with_output()?;
    Passed::equal(
        &(output.status.success(), String::from_utf8(output.stdout)?, Disk.read_text(&golden)?.to_string()),
        &(true, "recorded 1 goldens\n".to_owned(), "shown\n".to_owned()),
    )
}
