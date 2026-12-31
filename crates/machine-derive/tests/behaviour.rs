use std::ffi::OsStr;

use dispatch_ports::{Printed, Ran};
use file_ports::{Location, Text};
use json_ports::{Format, Json};
use machine::{Answered, Called, Driven, Ended, Exhausted, Played, Read, Recordings, Refusal, State, Tape};
use machine_derive::{Asking, Next, Request};
use newtype::Newtype;
use newtype_derive::{Display, Newtype};
use timer_ports::Wall;

#[derive(Newtype, Display, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
struct Named(String);

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = "echo", words("said", said), timeout = 30, answer = ran)]
struct Echoed {
    said: Named,
    directory: Location,
}

#[derive(Asking, Debug)]
struct Reading {
    #[asks]
    file: Read,
}

#[derive(Next, Debug)]
enum Stepped {
    Read(Boxed),
    Ended(Ended<Result<Text, Refusal>>),
}

#[derive(Asking, Debug)]
struct Boxed {
    held: Result<Text, Refusal>,
    #[asks]
    file: Read,
}

#[derive(Asking, Debug)]
struct Paired {
    #[asks]
    first: Read,
    #[asks]
    second: Option<Read>,
}

#[derive(Debug)]
struct Said;

impl State for Reading {
    type Next = Stepped;

    fn next(self, held: Self::Answer) -> Stepped {
        match held {
            Ok(read) => Stepped::Read(Boxed { held: Ok(read), file: self.file }),
            Err(refused) => Stepped::Ended(Ended::new(Err(refused))),
        }
    }
}

impl State for Boxed {
    type Next = Ended<Result<Text, Refusal>>;

    fn next(self, _again: Self::Answer) -> Ended<Result<Text, Refusal>> {
        Ended::new(self.held)
    }
}

impl State for Paired {
    type Next = Ended<Vec<Result<Text, Refusal>>>;

    fn next(self, read: Self::Answer) -> Self::Next {
        let PairedAsks { first, second } = read;
        Ended::new([first].into_iter().chain(second).collect())
    }
}

impl Said {
    const START: &'static str = "2026-12-12T00:00:00Z";

    fn at() -> Option<Wall> {
        Said::START.parse::<Wall>().into_iter().next()
    }

    fn reading() -> Reading {
        Reading { file: Said::file("/w/a.txt") }
    }

    fn file(path: impl Into<Location>) -> Read {
        Read::new(path.into())
    }

    fn echoed() -> Echoed {
        Echoed { said: Named::new(String::from("hello")), directory: Location::from("/w") }
    }

    fn played<S: Driven>(state: S, answers: &Text) -> Option<Played<S::Ended>> {
        let Ok(recorded) = Json::read::<Vec<Answered>>(&answers.to_string()) else { return None };
        Some(state.driven(Tape::new(Said::at()?, &Recordings::new(recorded))))
    }
}

#[test]
fn a_derived_request_spells_the_call_it_runs_and_hears_what_the_answer_ran() {
    let command = Said::echoed().call().command();
    let words = [command.get_program()].into_iter().chain(command.get_args());
    let ran = || Ran::Succeeded(Printed::new(String::from("said hello")));
    let heard = Said::at().map(|now| Echoed::read(Ok(ran()), now, now));
    assert_eq!(words.collect::<Vec<&OsStr>>(), ["echo", "said", "hello"].map(OsStr::new).to_vec());
    assert_eq!(heard, Some(Some(ran())));
}

#[test]
fn a_derived_asking_asks_the_fields_it_marks_and_the_state_steps_on_what_they_answer() {
    let answers = [r#"[{"Read":"a line"},{"Read":"another"}]"#, r#"[{"Read":"a line"}]"#, r#"["Missing"]"#];
    let [played, short, refused] = answers.map(|told| Said::played(Said::reading(), &Text::new(String::from(told))));
    assert_eq!(played, Some(Played::Out(Ok(Text::new(String::from("a line"))))));
    assert_eq!(short, Some(Played::Short(Exhausted)));
    assert_eq!(refused, Some(Played::Out(Err(Refusal::Missing))));
}

#[test]
fn a_state_that_asks_two_things_at_once_hears_each_answer_under_the_name_it_asked_by() {
    let paired = |second| Paired { first: Said::file("/w/a.txt"), second };
    let told = ["one", "two", r#"[{"Read":"one"},{"Read":"two"}]"#, r#"[{"Read":"one"}]"#];
    let [one, two, pair, single] = told.map(|said| Text::new(String::from(said)));
    let both = Said::played(paired(Some(Said::file("/w/b.txt"))), &pair);
    let alone = Said::played(paired(None), &single);
    assert_eq!(both, Some(Played::Out(vec![Ok(one.clone()), Ok(two)])));
    assert_eq!(alone, Some(Played::Out(vec![Ok(one)])));
}
