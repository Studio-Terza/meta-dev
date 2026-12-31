use std::process::ExitCode;

use console_ports::Shown;
use dispatch_ports::{Call, Complained, Output, Printed, Ran};
use file_ports::{Location, Text};
use json_ports::{Format, Json, Listing};
use machine::{Called, Driven, Ended, Played, Read, Recordings, Refusal, State, Tape};
use machine_derive::{Asking, Next, Request};
use newtype::Newtype;
use test_failure::{Failed, Passed};
use timer_ports::{Timeout, Wall};

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = "echo", words("said", said), timeout = 30, answer = ran)]
struct Echoed {
    said: Text,
    directory: Location,
}

#[derive(Request, Debug)]
#[request(program = "heard", words("-p"), fed = said, inherited, timeout = 60, answer = heard(Timeout), failed)]
struct Heard {
    said: Text,
    directory: Location,
}

#[derive(Request, Debug)]
#[request(program = "viewed", words("-j"), timeout = 60, answer = json(Timeout))]
struct Viewed {
    directory: Location,
}

#[derive(Request, Debug)]
#[request(program = "listed", words("-l"), timeout = 60, answer = listed(Listed))]
struct Listed {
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
    type Next = Stepped;

    fn next(self, ran: Self::Answer) -> Stepped {
        Stepped::Ended(Ended::new(Ok(ran)))
    }
}

impl Listing for Listed {
    type Item = Timeout;
    type Unread = <Timeout as std::str::FromStr>::Err;

    fn listed(text: &str) -> Result<Vec<Timeout>, Self::Unread> {
        text.parse().map(|timeout| vec![timeout])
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

#[test]
fn a_request_hands_its_settings_to_its_call_and_reads_its_answer_from_what_was_printed() -> Result<ExitCode, Failed> {
    let (at, minute) = ("2026-12-12T00:00:00Z".parse::<Wall>()?, Timeout::from(60));
    let directory = Location::from("/w");
    let called = |program: &str, word: &str| Call::new(program, vec![word.to_owned()], directory.clone(), minute);
    let heard = Heard { said: Text::new(String::from("a prompt")), directory: directory.clone() };
    let fed = called("heard", "-p").fed(String::from("a prompt")).printing(Output::Inherited);
    let succeeded = |text: &str| Ok(Ran::Succeeded(Printed::new(text.to_owned())));
    let failed = |text: &str| Ok(Ran::Failed(Printed::new(text.to_owned()), Complained::default()));
    Passed::all([
        Passed::equal(&heard.call(), &fed),
        Passed::equal(&Viewed { directory: directory.clone() }.call(), &called("viewed", "-j")),
        Passed::equal(&Listed { directory: directory.clone() }.call(), &called("listed", "-l")),
        Passed::equal(&Heard::read(failed("60s"), at, at)?, &minute),
        Passed::equal(&Viewed::read(succeeded("60"), at, at)?, &minute),
        Passed::equal(&Viewed::read(failed("60"), at, at).is_err(), &true),
        Passed::equal(&Listed::read(succeeded("60s"), at, at)?, &vec![minute]),
    ])
}
