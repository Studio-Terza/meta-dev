use std::process::ExitCode;

use console_ports::Shown;
use dispatch_ports::{Call, Printed, Ran, SystemShell};
use file_ports::{Disk, Files, Location, Text};
use golden_recorder::{Record, Records};
use port_core::Run;
use test_failure::{Failed, Passed};
use timer_ports::Timeout;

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
    let at = Location::from(scratch.path());
    let _made = Disk.create_directories(&at.join("goldens"))?;
    let recorder = env!("CARGO_BIN_EXE_golden-recorder");
    let call = Call::new(recorder, Vec::new(), at.clone(), Timeout::new(60)).fed(told);
    let run = Run::root();
    let said = run.port(SystemShell).ask(call)?;
    let written = Disk.read_text(&at.join("goldens/g.txt"))?;
    Passed::equal(
        &(said, written),
        &(Ran::Succeeded(Printed::new("recorded 1 goldens\n".to_owned())), Text::new("shown\n".to_owned())),
    )
}
