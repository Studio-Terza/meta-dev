use std::fmt::Display;

use dispatch_ports::{Built, Call, DispatchFailure, Fan, Lasting, Output, Ran, Started, SystemShell};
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
    seconds: Option<Timeout>,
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

#[derive(derive_more::Display, Clone, Copy, Debug)]
enum Here {
    #[display(".")]
    Place,
    #[display("env")]
    Program,
    #[display("echo")]
    Echo,
}

struct Echo;

impl Built for Echo {
    fn built() -> Text {
        Text::told(&Here::Echo)
    }
}

impl Spoken {
    fn call(&self) -> Call {
        let lasting = self.seconds.map_or(Lasting::Unbounded, Lasting::Within);
        let call = Call::new(self.program.clone(), self.arguments.clone(), Here::at(), lasting);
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
        Location::from(&Text::told(&Here::Place))
    }

    fn call(words: impl IntoIterator<Item: Display>, directory: Location, lasting: Lasting) -> Call {
        let arguments = words.into_iter().map(|word| Text::told(&word)).collect();
        Call::new(Text::told(&Here::Program), arguments, directory, lasting)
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
    let call =
        Here::call(["sort", "-u"], Location::from("work"), Lasting::Within(Timeout::new(3))).fed(Text::from("b"));
    let made = call.made(|program, arguments, fed| (program.to_string(), arguments.len(), fed.cloned()));
    assert_eq!(made, ("env".to_owned(), 2, Some(Text::from("b"))));
    assert_eq!(call.shown(Location::clone).to_string(), "+3 env sort -u in work fed:\nb\n\n");
    let hidden = call.shown(|_path| Location::default()).to_string();
    assert!(!hidden.contains("work"), "{hidden}");
}

#[test]
fn a_built_program_runs_in_the_place_of_the_one_its_call_names() -> Result<Passed, Failed> {
    let asked = Call::new(Text::from("false"), vec![Text::from("said")], Here::at(), Lasting::Unbounded);
    Passed::equal(&Echo.ran(asked)?, &Ran::Succeeded(Text::from("said\n")))
}

#[test]
fn a_call_given_a_home_runs_in_it() -> Result<Passed, Failed> {
    let call = Here::call(["sh", "-c", "printf %s \"$HOME\""], Here::at(), Lasting::Within(Timeout::new(3)));
    let ran = SystemShell.ask(call.homed(Location::from("/nowhere/home")))?;
    Passed::equal(&ran, &Ran::Succeeded(Text::from("/nowhere/home")))
}

#[test]
fn a_detached_call_answers_with_its_process_id_while_the_program_runs_on() -> Result<Passed, Failed> {
    let sleeping = Here::call(["sleep", "5"], Here::at(), Lasting::Detached);
    let started = SystemShell.ask(sleeping)?;
    let pid = Started::parsed(started.succeeded().ok_or("a detached call answers that it started")?)?.to_string();
    let bounded = Lasting::Within(Timeout::new(3));
    let killed = |signal| SystemShell.ask(Here::call(["kill", signal, &pid], Here::at(), bounded));
    let alive = killed("-0")?;
    let stopped = killed("-TERM")?;
    Passed::equal(&[alive, stopped].map(|ran| ran.succeeded().is_some()), &[true; 2])
}

#[test]
fn a_call_that_runs_past_its_deadline_dies_with_the_run_before_it_can_go_on() -> Result<Passed, Failed> {
    let shelled = |script: &str, directory: Location, timeout: u32| {
        SystemShell.ask(Here::call(["sh", "-c", script], directory, Lasting::Within(Timeout::new(timeout))))
    };
    let made = shelled("printf %s \"$(mktemp -d)\"", Here::at(), 3)?;
    let scratch = Location::from(made.succeeded().ok_or("a scratch directory to run in")?);
    let overdue = shelled("sleep 0.2; printf 'went on' > went-on", scratch.clone(), 0)?;
    let looked = shelled("sleep 0.3; test -e went-on", scratch.clone(), 3)?;
    let swept = SystemShell.ask(Here::call(["rm", "-r", &scratch.to_string()], Here::at(), Lasting::Unbounded))?;
    let found = [looked, swept].map(|ran| ran.succeeded().is_some());
    Passed::equal(&(overdue, found), &(Ran::Overdue, [false, true]))
}
