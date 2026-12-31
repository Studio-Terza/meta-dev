use std::process::ExitCode;

use console_ports::Shown;
use dispatch_ports::Ran;
use file_ports::{Location, Text};
use json_ports::{Format, Json};
use machine::{Driven, Ended, Played, Read, Recordings, Refusal, State, Tape};
use machine_derive::{Asking, Next, Request};
use test_failure::{Failed, Passed};
use timer_ports::Wall;

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = "echo", words("said", said), timeout = 30, answer = ran)]
struct Echoed {
    said: Text,
    directory: Location,
}

#[derive(Asking, Debug)]
struct Reading {
    #[asks]
    first: Read,
    #[asks]
    second: Option<Read>,
    then: Echoed,
}

#[derive(Asking, Debug)]
struct Echoing {
    #[asks]
    echoed: Echoed,
}

#[derive(Next, Debug)]
enum Stepped {
    Echoing(Echoing),
    Ended(Ended<Result<Option<Ran>, Refusal>>),
}

impl State for Reading {
    type Next = Stepped;

    fn next(self, ReadingAsks { first, second }: Self::Answer) -> Stepped {
        match [first].into_iter().chain(second).collect::<Result<Vec<Text>, Refusal>>() {
            Ok(_read) => Stepped::Echoing(Echoing { echoed: self.then }),
            Err(refused) => Stepped::Ended(Ended::new(Err(refused))),
        }
    }
}

impl State for Echoing {
    type Next = Ended<Result<Option<Ran>, Refusal>>;

    fn next(self, ran: Self::Answer) -> Self::Next {
        Ended::new(Ok(ran))
    }
}

#[test]
fn a_state_asks_the_fields_it_marks_and_steps_on_their_answers_into_the_request_it_spells() -> Result<ExitCode, Failed>
{
    let played = |second: Option<&str>, answers: &str| -> Result<(String, Shown), Failed> {
        let recordings = Recordings::new(Json::read(answers)?);
        let then = Echoed { said: Text::new(String::from("hello")), directory: Location::from("/w") };
        let file = |path: &str| Read::new(Location::from(path));
        let reading = Reading { first: file("/a"), second: second.map(file), then };
        let shown = match reading.driven(Tape::new("2026-12-12T00:00:00Z".parse::<Wall>()?, &recordings)) {
            Played::Out(Ok(Some(Ran::Succeeded(printed)))) => printed.to_string(),
            other => format!("{other:?}"),
        };
        Ok((shown, recordings.told()))
    };
    let told = |said: &str, asked: &str| (String::from(said), Shown::said(asked));
    let asked = "read /a\nread /b\nrun 1 at once\n+30 echo said hello in /w\n";
    let ran = r#"[{"Read":"one"},{"Read":"two"},{"Succeeded":"heard"}]"#;
    Passed::all([
        Passed::equal(&played(Some("/b"), ran)?, &told("heard", asked)),
        Passed::equal(&played(None, r#"["Missing"]"#)?, &told("Out(Err(Missing))", "read /a\n")),
        Passed::equal(&played(None, r#"[{"Read":"one"}]"#)?.0, &String::from("Short(Exhausted)")),
    ])
}
