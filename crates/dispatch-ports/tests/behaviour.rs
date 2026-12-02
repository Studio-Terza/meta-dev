use std::process::ExitCode;
use std::thread;
use std::time::Duration;

use dispatch_ports::{Call, DispatchFailure, Printed, Ran, Shell, SystemShell, shell_ops};
use file_ports::Location;
use port_core::{Calls, Run};
use serde::Deserialize;
use test_failure::{Failed, Passed};
use timer_ports::Timeout;

#[derive(Debug, Deserialize)]
struct Fixture {
    call: Vec<Spoken>,
}

#[derive(Debug, Deserialize)]
struct Spoken {
    program: String,
    arguments: Vec<String>,
    fed: Option<String>,
    seconds: u32,
    #[serde(default)]
    output: Output,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Output {
    #[default]
    Captured,
    Inherited,
}

impl Spoken {
    fn call(&self) -> Call {
        let call = Call::new(
            self.program.clone(),
            self.arguments.clone(),
            Location::from(env!("CARGO_MANIFEST_DIR")),
            Timeout::new(self.seconds),
        );
        let shown = match self.output {
            Output::Captured => call,
            Output::Inherited => call.inherited(),
        };
        match self.fed.clone() {
            Some(fed) => shown.fed(fed),
            None => shown,
        }
    }
}

#[test]
fn each_shell_call_returns_its_printing_and_whether_it_succeeded_failed_or_ran_past_its_deadline()
-> Result<ExitCode, Failed> {
    let cases: Fixture = test_failure::cases!("tests/calls.toml")?;
    let run = Run::root();
    let shown = {
        let shell = run.port(SystemShell);
        let calls: Vec<Call> = cases.call.iter().map(Spoken::call).collect();
        let fanned: Vec<Result<Ran, DispatchFailure>> = shell.fanned(&calls);
        let first = calls.first().ok_or("no calls")?;
        let alone = shell.ran(first)?;
        let ran: Vec<String> = fanned
            .into_iter()
            .zip(&cases.call)
            .map(|(ran, spoken)| {
                format!("{:?} {:?} -> {:?}\n", spoken.arguments, spoken.fed, ran.map_err(|failed| failed.to_string()))
            })
            .collect();
        format!("{}alone {alone:?}\n", ran.concat())
    };
    let snapshot = run.finish();
    let counted = [snapshot.calls::<shell_ops::Fanned>(), snapshot.calls::<shell_ops::Ran>()];
    assert_eq!(counted, [Calls::new(1); 2]);
    test_failure::golden!("tests/ran.txt").checked(shown)
}

#[test]
fn a_call_made_long_before_it_runs_still_gets_its_whole_timeout() -> Result<ExitCode, Failed> {
    let call = Call::new("sleep", vec!["1".to_owned()], Location::from(env!("CARGO_MANIFEST_DIR")), Timeout::new(2));
    thread::sleep(Duration::from_secs(2));
    let run = Run::root();
    let ran = run.port(SystemShell).ran(&call)?;
    Passed::equal(&ran, &Ran::Succeeded(Printed::default()))
}
