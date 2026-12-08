use std::process::ExitCode;

use console_ports::Shown;
use dispatch_ports::{Call, Complained, Printed, Ran, SystemShell};
use file_ports::Location;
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
fn the_recorder_says_how_many_goldens_it_heard() -> Result<ExitCode, Failed> {
    let here = Location::from(env!("CARGO_MANIFEST_DIR"));
    let call = Call::new(env!("CARGO_BIN_EXE_golden-recorder"), Vec::new(), here, Timeout::new(30));
    let ran = Run::root().port(SystemShell).ask(call.fed("running 1 test\nok\n".to_owned()))?;
    Passed::equal(&ran, &Ran::Succeeded(Printed::new("recorded 0 goldens\n".to_owned()), Complained::default()))
}
