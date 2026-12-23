use dispatch_derive::Built;
use dispatch_ports::{Built, Call, Ran};
use file_ports::{Location, Text};
use golden_recorder::{Record, Records};
use json_ports::Json;
use scratch_ports::Scratch;
use test_failure::{Failed, Passed};
use timer_ports::Timeout;

#[derive(Built)]
#[built("golden-recorder")]
struct Recorder;

#[test]
fn the_recorder_writes_only_the_records_in_a_test_log_and_says_how_many() -> Result<Passed, Failed> {
    let scratch = Scratch::made()?;
    let standing = Location::from("goldens/g.txt");
    let _old = scratch.holding(&standing, &Text::from("old\n"))?;
    let record = Record { path: standing, text: Text::from("shown\n") };
    let stray = Record { path: Location::from("nowhere/g.txt"), ..record.clone() };
    let told = |logged: &Record| -> Result<Text, Failed> {
        let spoken = Json::Compact.written(logged)?;
        Ok(Text::new(format!("running 1 test\nError: golden-differs\n{spoken}\n{{\"path\": 1}}\nnoise\n")))
    };
    let recorded = |logged: &Record| -> Result<Ran, Failed> {
        let call = Call::new(Text::from("golden-recorder"), Vec::new(), scratch.root(), Timeout::new(60));
        Ok(Recorder.ran(call.fed(told(logged)?))?)
    };
    let refused = matches!(recorded(&stray)?, Ran::Failed(printed, _complained) if printed == Text::default());
    Passed::equal(
        &(Records::from(&told(&record)?), recorded(&record)?, refused),
        &(Records::from(vec![record]), Ran::Succeeded(Text::from("recorded 1 goldens\n")), true),
    )
}
