use dispatch_derive::Built;
use dispatch_ports::{Built, Call, Lasting, Ran};
use file_ports::{Joint, Text};
use golden::Record;
use golden_recorder::Records;
use json_ports::Json;
use scratch_ports::Scratch;
use test_failure::{Exit, Failed, Passed};
use timer_ports::Timeout;
use toml_derive::Configured;
use toml_ports::Configured;

#[derive(Built)]
#[built("golden-recorder")]
struct Recorder;

#[derive(Configured, Debug, serde::Deserialize)]
#[configured("log.toml")]
struct Log {
    old: Text,
    opening: Text,
    ending: Text,
    said: Text,
    timeout: Timeout,
    record: Record,
    stray: Record,
}

impl Log {
    fn told(&self, logged: &Record) -> Result<Text, Failed> {
        let spoken = Json::Compact.written(logged)?;
        Ok(Joint::Run.joining([&self.opening, &spoken, &self.ending]))
    }
}

#[test]
fn the_recorder_writes_only_the_records_in_a_test_log_and_says_how_many() -> Result<Exit, Failed> {
    let log = Log::configured()?;
    let scratch = Scratch::made()?;
    let _old = scratch.holding(&log.record.path, &log.old)?;
    let recorded = |logged: &Record| -> Result<Ran, Failed> {
        let call = Call::new(Recorder::built(), Vec::new(), scratch.root(), Lasting::Within(log.timeout));
        Ok(Recorder.ran(call.fed(log.told(logged)?))?)
    };
    let printed = match recorded(&log.stray)? {
        Ran::Failed(printed, _complained) => Some(printed),
        Ran::Succeeded(_) | Ran::Overdue => None,
    };
    Passed::all([
        Passed::equal(&Records::from(&log.told(&log.record)?), &Records::from(vec![log.record.clone()])),
        Passed::equal(&recorded(&log.record)?, &Ran::Succeeded(log.said.clone())),
        Passed::equal(&printed, &Some(Text::default())),
    ])
}
