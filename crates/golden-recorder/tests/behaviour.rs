use dispatch_ports::{Call, Ran, SystemShell};
use file_ports::{Disk, Files, Location, Text};
use golden_recorder::{Record, Records};
use json_ports::Json;
use port_core::Run;
use test_failure::{Failed, Passed, Scratch};
use timer_ports::Timeout;

#[test]
fn the_recorder_hears_only_the_records_in_a_test_log_and_writes_each_where_it_says() -> Result<Passed, Failed> {
    let scratch = Scratch::made()?;
    let record = Record { path: Location::from("goldens/g.txt"), text: Text::from("shown\n") };
    let spoken = Json::Compact.written(&record)?;
    let told = Text::new(format!("running 1 test\nError: golden-differs\n{spoken}\n{{\"path\": 1}}\nnoise\n"));
    let at = scratch.root();
    let _made = Disk.create_directories(&at.join("goldens"))?;
    let recorder = Text::from(env!("CARGO_BIN_EXE_golden-recorder"));
    let call = Call::new(recorder, Vec::new(), at.clone(), Timeout::new(60)).fed(told.clone());
    let run = Run::root();
    let said = run.port(SystemShell).ask(call)?;
    let written = Disk.read_text(&at.join("goldens/g.txt"))?;
    Passed::equal(
        &(Records::from(&told), said, written),
        &(Records::from(vec![record]), Ran::Succeeded(Text::from("recorded 1 goldens\n")), Text::from("shown\n")),
    )
}
