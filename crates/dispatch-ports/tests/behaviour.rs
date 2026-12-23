use dispatch_ports::{Call, DispatchFailure, Fan, Output, Ran, Started, SystemShell};
use failure_derive::Embedded;
use file_ports::{Location, Text};
use json_ports::Grammar;
use number_ports::Count;
use port_core::Run;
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

    fn call(program: &str, words: &[&str], directory: Location, timeout: Timeout) -> Call {
        Call::new(Text::from(program), words.iter().map(|word| Text::from(*word)).collect(), directory, timeout)
    }
}

#[test]
fn each_shell_call_returns_its_printing_and_whether_it_succeeded_failed_or_ran_past_its_deadline()
-> Result<Passed, Failed> {
    let cases: Fixture = Goldens::tree().cases(&Location::from("calls.toml"))?;
    let run = Run::root();
    let shown = {
        let shell = run.port(SystemShell);
        let calls: Vec<Call> = cases.call.iter().map(Spoken::call).collect();
        let first = calls.first().cloned().ok_or("no calls")?;
        let fanned: Vec<Result<Ran, DispatchFailure>> = shell.ask(Fan::new(calls));
        let alone = shell.ask(first)?;
        let ran: Vec<String> = fanned
            .iter()
            .zip(&cases.call)
            .map(|(answered, spoken)| {
                let told = answered.as_ref().map_err(ToString::to_string);
                format!("{:?} {:?} -> {told:?}\n", spoken.arguments, spoken.fed)
            })
            .collect();
        format!("{}alone {alone:?}\n", ran.concat())
    };
    let snapshot = run.finish();
    let counted = [snapshot.calls::<Fan>(), snapshot.calls::<Call>()];
    assert_eq!(counted, [Count::new(1); 2]);
    Goldens::tree().golden(&Location::from("ran.txt")).checked(shown)
}

#[test]
fn a_call_gives_back_what_it_asks_and_shows_it_as_one_line() {
    let call = Here::call("sort", &["-u", "a.txt"], Location::from("work"), Timeout::new(3)).fed(Text::from("b"));
    let made = call.made(|program, arguments, fed| (program.to_string(), arguments.len(), fed.cloned()));
    assert_eq!(made, ("sort".to_owned(), 2, Some(Text::from("b"))));
    assert_eq!(call.shown(Location::clone).to_string(), "+3 sort -u a.txt in work fed:\nb\n\n");
    assert_eq!(call.shown(|_path| Location::default()).to_string(), "+3 sort   fed:\nb\n\n");
}

#[test]
fn a_detached_call_answers_with_its_process_id_while_the_program_runs_on_past_its_deadline() -> Result<Passed, Failed> {
    let run = Run::root();
    let shell = run.port(SystemShell);
    let sleeping = Here::call("sleep", &["5"], Here::at(), Timeout::new(0)).printing(Output::Detached);
    let started = shell.ask(sleeping)?;
    let pid = Started::parsed(started.succeeded().ok_or("a detached call answers that it started")?)?.to_string();
    let checked = |words: &[&str]| shell.ask(Here::call("kill", words, Here::at(), Timeout::new(3)));
    let alive = checked(&["-0", &pid])?;
    let stopped = checked(&[&pid])?;
    Passed::equal(&[alive, stopped].map(|ran| ran.succeeded().is_some()), &[true; 2])
}

#[test]
fn a_call_that_runs_past_its_deadline_dies_with_the_run_before_it_can_go_on() -> Result<Passed, Failed> {
    let run = Run::root();
    let shell = run.port(SystemShell);
    let shelled = |script: &str, directory: Location, timeout: u32| {
        shell.ask(Here::call("sh", &["-c", script], directory, Timeout::new(timeout)))
    };
    let made = shelled("printf %s \"$(mktemp -d)\"", Here::at(), 3)?;
    let scratch = Location::from(made.succeeded().ok_or("a scratch directory to run in")?);
    let overdue = shelled("sleep 0.2; printf 'went on' > went-on", scratch.clone(), 0)?;
    let looked = shelled("sleep 0.3; test -e went-on", scratch.clone(), 3)?;
    let swept = shell.ask(Here::call("rm", &["-r", &scratch.to_string()], Here::at(), Timeout::new(3)))?;
    let found = [looked, swept].map(|ran| ran.succeeded().is_some());
    Passed::equal(&(overdue, found), &(Ran::Overdue, [false, true]))
}
