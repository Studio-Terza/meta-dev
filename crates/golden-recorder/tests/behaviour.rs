use std::fs;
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
fn the_recorder_says_how_many_goldens_it_heard_and_writes_each_where_its_record_says() -> Result<ExitCode, Failed> {
    let scratch = tempfile::tempdir()?;
    let record = Record::new(&Location::from("goldens/g.txt"), &Shown::said("shown\n"));
    let told = format!("running 1 test\nError: {}\nnoise\n", record.marked()?.read());
    fs::create_dir_all(scratch.path().join("goldens"))?;
    let recorded = |heard: &str| -> Result<(bool, String), Failed> {
        let mut child = Command::new(env!("CARGO_BIN_EXE_golden-recorder"))
            .current_dir(scratch.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        child.stdin.take().ok_or("the recorder takes input")?.write_all(heard.as_bytes())?;
        let output = child.wait_with_output()?;
        Ok((output.status.success(), String::from_utf8(output.stdout)?))
    };
    let quiet = recorded("running 1 test\nok\n")?;
    let kept = recorded(&told)?;
    let written = fs::read_to_string(scratch.path().join("goldens/g.txt"))?;
    Passed::equal(
        &(quiet, kept, written),
        &((true, "recorded 0 goldens\n".to_owned()), (true, "recorded 1 goldens\n".to_owned()), "shown\n".to_owned()),
    )
}
