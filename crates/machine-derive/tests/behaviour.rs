use std::future::{Ready, ready};
use std::process::ExitCode;

use console_ports::Shown;
use dispatch_ports::{Call, Complained, Output, Printed, Ran, Unanswered};
use file_ports::{Location, Text};
use json_ports::{Format, Json};
use machine::{Called, Driven, Read, Refusal, State};
use machine_derive::{Asking, Request};
use newtype::Newtype;
use recordings::Recordings;
use test_failure::{Failed, Passed};
use timer_ports::Timeout;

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
#[request(program = "viewed", words("-j"), timeout = 60, answer = heard(Timeout))]
struct Viewed {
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

impl State for Reading {
    type Failure = Refusal;
    type Next = Echoing;

    fn next(self, ReadingAsks { .. }: Self::Answer) -> Result<Echoing, Refusal> {
        Ok(Echoing { echoed: self.then })
    }
}

impl State for Echoing {
    type Failure = Refusal;
    type Next = Ready<Ran>;

    fn next(self, ran: Ran) -> Result<Ready<Ran>, Refusal> {
        Ok(ready(ran))
    }
}

#[test]
fn a_state_asks_the_fields_it_marks_and_steps_on_their_answers_into_the_request_it_spells() -> Result<ExitCode, Failed>
{
    let played = |second: Option<&str>, answers: &str| -> Result<(Result<Ran, String>, Shown), Failed> {
        let recordings = Recordings::new(Json::read(answers)?);
        let then = Echoed { said: Text::new(String::from("hello")), directory: Location::from("/w") };
        let file = |path: &str| Read::new(Location::from(path));
        let reading = Reading { first: file("/a"), second: second.map(file), then };
        Ok((reading.driven(&recordings).map_err(|refused| refused.to_string()), recordings.told()))
    };
    let asked = "read /a\nread /b\nrun 1 at once\n+30 echo said hello in /w\n";
    let ran = r#"[{"Read":"one"},{"Read":"two"},{"Succeeded":"heard"}]"#;
    let heard = Ok(Ran::Succeeded(Printed::new(String::from("heard"))));
    let missing = Err(String::from("read /a: it does not exist"));
    Passed::all([
        Passed::equal(&played(Some("/b"), ran)?, &(heard, Shown::said(asked))),
        Passed::equal(&played(None, r#"["Missing"]"#)?, &(missing, Shown::said("read /a\n"))),
    ])
}

#[test]
fn a_request_hands_its_settings_to_its_call_and_reads_its_answer_from_what_was_printed() -> Result<ExitCode, Failed> {
    let minute = Timeout::from(60);
    let directory = Location::from("/w");
    let called = |program: &str, word: &str| Call::new(program, vec![word.to_owned()], directory.clone(), minute);
    let heard = Heard { said: Text::new(String::from("a prompt")), directory: directory.clone() };
    let fed = called("heard", "-p").fed(String::from("a prompt")).printing(Output::Inherited);
    let succeeded = |text: &str| Ran::Succeeded(Printed::new(text.to_owned()));
    let failed = |text: &str| Ran::Failed(Printed::new(text.to_owned()), Complained::new(String::from("torn")));
    let refused = Viewed::read(failed("60s")).map_err(|refused| refused.to_string());
    let torn = Err(Unanswered::Failed(Complained::new(String::from("torn"))).to_string());
    Passed::all([
        Passed::equal(&heard.call(), &fed),
        Passed::equal(&Viewed { directory: directory.clone() }.call(), &called("viewed", "-j")),
        Passed::equal(&Heard::read(failed("60s"))?, &minute),
        Passed::equal(&Viewed::read(succeeded("60s"))?, &minute),
        Passed::equal(&refused, &torn),
    ])
}
