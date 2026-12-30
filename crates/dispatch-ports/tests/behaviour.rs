use std::convert::Infallible;
use std::process::ExitCode;
use std::str::FromStr;
use std::vec;

use dispatch_ports::{Call, DispatchFailure, Fan, Output, Printed, Ran, Started, SystemShell};
use file_ports::Location;
use json_derive::Foreign;
use newtype::Newtype;
use newtype_derive::Newtype;
use port_core::{Op, Run};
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

#[derive(Foreign, Debug, PartialEq, Eq)]
struct Letters(Vec<Lettered>);

#[derive(Newtype, Debug, PartialEq, Eq)]
struct Lettered(String);

impl FromStr for Letters {
    type Err = Infallible;

    fn from_str(printed: &str) -> Result<Letters, Infallible> {
        Ok(Letters(printed.chars().map(|letter| Lettered::new(letter.to_string())).collect()))
    }
}

impl IntoIterator for Letters {
    type Item = Lettered;
    type IntoIter = vec::IntoIter<Lettered>;

    fn into_iter(self) -> vec::IntoIter<Lettered> {
        self.0.into_iter()
    }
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
        let complained: Vec<String> = fanned
            .iter()
            .filter_map(|answered| match answered {
                Ok(Ran::Failed(_printed, complained)) => Some(complained.to_string()),
                Ok(Ran::Succeeded(..) | Ran::Overdue) | Err(..) => None,
            })
            .collect();
        let handed = fanned.iter().filter_map(|answered| answered.as_ref().into_iter().next());
        let read: Vec<Option<String>> = handed
            .map(|answered| match answered {
                Ran::Succeeded(printed) => Some(printed.to_string()),
                Ran::Failed(..) | Ran::Overdue => None,
            })
            .collect();
        let wanted = [Some("a prompt handed on standard input"), None, Some("read nothing"), Some(""), None];
        assert_eq!(complained, ["complained"]);
        assert_eq!(read, wanted.map(|printed| printed.map(str::to_owned)));
        format!("{}alone {alone:?}\n", ran.concat())
    };
    assert_eq!(run.finish().to_string(), format!("{} 1, {} 1", Call::NAME, Fan::NAME));
    test_failure::golden!("tests/ran.txt").checked(shown)
}

#[test]
fn a_call_shows_its_words_its_directory_and_what_it_is_fed() {
    let words = ["-n", "a line"].map(str::to_owned);
    let call = Call::new("echo", Vec::from(words), Location::from("/w"), Timeout::new(3));
    assert_eq!(call.to_string(), "echo -n a line in /w");
    assert_eq!(call.fed("a prompt".to_owned()).to_string(), "echo -n a line in /w fed:\na prompt");
}

#[test]
fn what_a_call_printed_lists_the_items_a_listing_reads_in_it() {
    let printed = Printed::new("ab".to_owned());
    let letters = ["a", "b"].map(|letter| Lettered::new(letter.to_owned()));
    assert_eq!(printed.listed::<Letters>(), Ok(Vec::from(letters)));
}

#[test]
fn a_detached_call_answers_with_its_process_id_while_the_program_runs_on_past_its_deadline() -> Result<ExitCode, Failed>
{
    let run = Run::root();
    let shell = run.port(SystemShell);
    let here = Location::from(env!("CARGO_MANIFEST_DIR"));
    let words = |said: &[&str]| said.iter().map(|word| (*word).to_owned()).collect();
    let sleeping = Call::new("sleep", words(&["5"]), here.clone(), Timeout::new(0)).printing(Output::Detached);
    let Ran::Succeeded(printed) = shell.ask(sleeping)? else {
        return Err("a detached call answers that it started".into());
    };
    let pid = printed.parsed::<Started>()?.to_string();
    let checked =
        |program: &str, said: &[&str]| shell.ask(Call::new(program, words(said), here.clone(), Timeout::new(3)));
    let alive = checked("kill", &["-0", &pid])?;
    let stopped = checked("kill", &[&pid])?;
    Passed::equal(&[alive, stopped].map(|ran| matches!(ran, Ran::Succeeded(_))), &[true; 2])
}

#[test]
fn a_call_that_runs_past_its_deadline_dies_with_the_run_before_it_can_go_on() -> Result<ExitCode, Failed> {
    let run = Run::root();
    let shell = run.port(SystemShell);
    let here = Location::from(env!("CARGO_MANIFEST_DIR"));
    let words = |said: &[&str]| said.iter().map(|word| (*word).to_owned()).collect();
    let making = words(&["-c", "printf %s \"$(mktemp -d)\""]);
    let Ran::Succeeded(made) = shell.ask(Call::new("sh", making, here.clone(), Timeout::new(3)))? else {
        return Err("a scratch directory to run in".into());
    };
    let scratch = Location::from(made.to_string());
    let going = words(&["-c", "sleep 0.2; printf 'went on' > went-on"]);
    let overdue = shell.ask(Call::new("sh", going, scratch.clone(), Timeout::new(0)))?;
    let looking = words(&["-c", "sleep 0.3; test -e went-on"]);
    let looked = shell.ask(Call::new("sh", looking, scratch.clone(), Timeout::new(3)))?;
    let swept = shell.ask(Call::new("rm", words(&["-r", &scratch.display().to_string()]), here, Timeout::new(3)))?;
    let found = [looked, swept].map(|ran| matches!(ran, Ran::Succeeded(_)));
    Passed::equal(&(overdue, found), &(Ran::Overdue, [false, true]))
}
