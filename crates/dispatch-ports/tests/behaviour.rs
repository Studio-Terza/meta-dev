use std::process::ExitCode;

use dispatch_ports::{Call, DispatchFailure, Fan, Output, Ran, Started, SystemShell};
use file_ports::Location;
use json_ports::Grammar;
use port_core::{Calls, Run};
use test_failure::{Failed, Passed};
use timer_ports::Timeout;

#[derive(Debug, serde::Deserialize)]
struct Fixture {
    call: Vec<Spoken>,
}

#[derive(Debug, serde::Deserialize)]
struct Spoken {
    program: String,
    arguments: Vec<String>,
    fed: Option<String>,
    seconds: u32,
    #[serde(default)]
    output: Shown,
}

#[derive(Debug, Default, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
enum Shown {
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
            Shown::Captured => call,
            Shown::Inherited => call.printing(Output::Inherited),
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
        let first = calls.first().cloned().ok_or("no calls")?;
        let named: Vec<(String, Option<String>)> =
            calls.iter().map(|call| (call.program().to_owned(), call.input().map(str::to_owned))).collect();
        let asked: Vec<(String, Option<String>)> =
            cases.call.iter().map(|case| (case.program.clone(), case.fed.clone())).collect();
        assert_eq!(named, asked);
        let fanned: Vec<Result<Ran, DispatchFailure>> = shell.ask(Fan::new(calls));
        let alone = shell.ask(first)?;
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
    let counted = [snapshot.calls::<Fan>(), snapshot.calls::<Call>()];
    assert_eq!(counted, [Calls::new(1); 2]);
    test_failure::golden!("tests/ran.txt").checked(shown)
}

#[test]
fn a_detached_call_answers_with_its_process_id_while_the_program_runs_on_past_its_deadline() -> Result<ExitCode, Failed>
{
    let run = Run::root();
    let shell = run.port(SystemShell);
    let here = Location::from(env!("CARGO_MANIFEST_DIR"));
    let words = |said: &[&str]| said.iter().map(|word| (*word).to_owned()).collect();
    let sleeping = Call::new("sleep", words(&["5"]), here.clone(), Timeout::new(0)).printing(Output::Detached);
    let started = shell.ask(sleeping)?;
    let printed = started.succeeded().ok_or("a detached call answers that it started")?;
    let pid = Started::parsed(printed.read())?.shown();
    let checked =
        |program: &str, said: &[&str]| shell.ask(Call::new(program, words(said), here.clone(), Timeout::new(3)));
    let alive = checked("kill", &["-0", &pid])?;
    let stopped = checked("kill", &[&pid])?;
    Passed::equal(&[alive, stopped].map(|ran| ran.succeeded().is_some()), &[true; 2])
}

#[test]
fn a_call_that_runs_past_its_deadline_dies_with_the_run_before_it_can_go_on() -> Result<ExitCode, Failed> {
    let run = Run::root();
    let shell = run.port(SystemShell);
    let here = Location::from(env!("CARGO_MANIFEST_DIR"));
    let words = |said: &[&str]| said.iter().map(|word| (*word).to_owned()).collect();
    let making = words(&["-c", "printf %s \"$(mktemp -d)\""]);
    let made = shell.ask(Call::new("sh", making, here.clone(), Timeout::new(3)))?;
    let scratch = Location::from(made.succeeded().ok_or("a scratch directory to run in")?.read());
    let going = words(&["-c", "sleep 0.2; printf 'went on' > went-on"]);
    let overdue = shell.ask(Call::new("sh", going, scratch.clone(), Timeout::new(0)))?;
    let looking = words(&["-c", "sleep 0.3; test -e went-on"]);
    let looked = shell.ask(Call::new("sh", looking, scratch.clone(), Timeout::new(3)))?;
    let swept = shell.ask(Call::new("rm", words(&["-r", &scratch.to_string_lossy()]), here, Timeout::new(3)))?;
    let found = [looked.succeeded(), swept.succeeded()].map(|printing| printing.is_some());
    Passed::equal(&(overdue, found), &(Ran::Overdue, [false, true]))
}
