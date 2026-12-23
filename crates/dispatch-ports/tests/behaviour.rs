use std::fmt::Display;

use dispatch_ports::{Call, DispatchFailure, Fan, Output, OwnProgram, Ran, Started, SystemShell};
use failure_derive::Embedded;
use file_ports::{Location, Text};
use json_ports::Grammar;
use port_core::Serve;
use test_failure::{Embedded, Failed, Passed};
use timer_ports::Timeout;

#[derive(Embedded)]
#[embedded("calls.toml", "ran.txt")]
struct Goldens;

#[derive(Debug, serde::Deserialize)]
struct Fixture {
    call: Vec<Spoken>,
}

#[derive(Debug, serde::Deserialize)]
struct Spoken {
    program: Text,
    arguments: Vec<Text>,
    fed: Option<Text>,
    seconds: Timeout,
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

struct Here;

impl Spoken {
    fn call(&self) -> Call {
        let call = Call::new(self.program.clone(), self.arguments.clone(), Here::at(), self.seconds);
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

impl Here {
    fn at() -> Location {
        Location::from(env!("CARGO_MANIFEST_DIR"))
    }

    fn call(words: impl IntoIterator<Item: Display>, directory: Location, timeout: Timeout) -> Call {
        Call::new(Text::from("env"), words.into_iter().map(|word| Text::told(&word)).collect(), directory, timeout)
    }
}

#[test]
fn each_shell_call_returns_its_printing_and_whether_it_succeeded_failed_or_ran_past_its_deadline()
-> Result<Passed, Failed> {
    let cases: Fixture = Goldens::tree().cases(&Location::from("calls.toml"))?;
    let calls: Vec<Call> = cases.call.iter().map(Spoken::call).collect();
    let first = calls.first().cloned().ok_or("no calls")?;
    let fanned: Vec<Result<Ran, DispatchFailure>> = SystemShell.ask(Fan::new(calls));
    let alone = SystemShell.ask(first)?;
    let ran: Vec<String> = fanned
        .iter()
        .zip(&cases.call)
        .map(|(answered, spoken)| {
            let told = answered.as_ref().map_err(ToString::to_string);
            format!("{:?} {:?} -> {told:?}\n", spoken.arguments, spoken.fed)
        })
        .collect();
    Goldens::tree().golden(&Location::from("ran.txt")).checked(format_args!("{}alone {alone:?}\n", ran.concat()))
}

#[test]
fn a_call_gives_back_what_it_asks_and_shows_it_as_one_line() {
    let call = Here::call(["sort", "-u"], Location::from("work"), Timeout::new(3)).fed(Text::from("b"));
    let made = call.made(|program, arguments, fed| (program.to_string(), arguments.len(), fed.cloned()));
    assert_eq!(made, ("env".to_owned(), 2, Some(Text::from("b"))));
    assert_eq!(call.shown(Location::clone).to_string(), "+3 env sort -u in work fed:\nb\n\n");
    let hidden = call.shown(|_path| Location::default()).to_string();
    assert!(!hidden.contains("work"), "{hidden}");
}

#[test]
fn a_package_without_programs_starts_none_under_its_own_program() {
    let asked = |program: &str| Call::new(Text::from(program), Vec::new(), Here::at(), Timeout::new(3));
    let refused = ["sh", "design"].map(|program| OwnProgram.ask(asked(program)));
    assert!(refused.iter().all(|ran| matches!(ran, Err(DispatchFailure::Foreign(_)))), "{refused:?}");
}

#[test]
fn a_call_given_a_home_runs_in_it() -> Result<Passed, Failed> {
    let call = Here::call(["sh", "-c", "printf %s \"$HOME\""], Here::at(), Timeout::new(3));
    let ran = SystemShell.ask(call.homed(Location::from("/nowhere/home")))?;
    Passed::equal(&ran, &Ran::Succeeded(Text::from("/nowhere/home")))
}

#[test]
fn a_detached_call_answers_with_its_process_id_while_the_program_runs_on_past_its_deadline() -> Result<Passed, Failed> {
    let sleeping = Here::call(["sleep", "5"], Here::at(), Timeout::new(0)).printing(Output::Detached);
    let started = SystemShell.ask(sleeping)?;
    let pid = Started::parsed(started.succeeded().ok_or("a detached call answers that it started")?)?.to_string();
    let killed = |signal| SystemShell.ask(Here::call(["kill", signal, &pid], Here::at(), Timeout::new(3)));
    let alive = killed("-0")?;
    let stopped = killed("-TERM")?;
    Passed::equal(&[alive, stopped].map(|ran| ran.succeeded().is_some()), &[true; 2])
}

#[test]
fn a_call_that_runs_past_its_deadline_dies_with_the_run_before_it_can_go_on() -> Result<Passed, Failed> {
    let shelled = |script: &str, directory: Location, timeout: u32| {
        SystemShell.ask(Here::call(["sh", "-c", script], directory, Timeout::new(timeout)))
    };
    let made = shelled("printf %s \"$(mktemp -d)\"", Here::at(), 3)?;
    let scratch = Location::from(made.succeeded().ok_or("a scratch directory to run in")?);
    let overdue = shelled("sleep 0.2; printf 'went on' > went-on", scratch.clone(), 0)?;
    let looked = shelled("sleep 0.3; test -e went-on", scratch.clone(), 3)?;
    let swept = SystemShell.ask(Here::call(["rm", "-r", &scratch.to_string()], Here::at(), Timeout::new(3)))?;
    let found = [looked, swept].map(|ran| ran.succeeded().is_some());
    Passed::equal(&(overdue, found), &(Ran::Overdue, [false, true]))
}
