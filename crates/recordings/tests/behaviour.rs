use std::process::ExitCode;

use console_ports::Shown;
use dispatch_ports::{Call, Complained, Printed, Ran};
use file_ports::{Bytes, Location, Size, Text};
use machine::{Answerer, Commit, Fetch, Idle, List, Make, Read, ReadFrom, Request, Write, Written};
use newtype::Newtype;
use recordings::{Answered, Recordings};
use store_ports::{Fetches, Prepared, Query, Sql, StoreFailure, Value};
use test_failure::{Failed, Passed};
use timer_ports::{Elapsed, Timeout};

#[derive(json_derive::Foreign, Debug, serde::Deserialize)]
struct Answers {
    read: Vec<Answered>,
    missing: Vec<Answered>,
    refused: Vec<Answered>,
    idled: Vec<Answered>,
    listed: Vec<Answered>,
    written: Vec<Answered>,
    ran: Vec<Answered>,
    rows: Vec<Answered>,
    committed: Vec<Answered>,
}

#[derive(Clone, Copy, Debug)]
struct Asking;

#[derive(Debug, PartialEq)]
struct Heard<Answer>(Result<Answer, String>, Shown);

impl Answers {
    fn of() -> Result<Answers, Failed> {
        test_failure::Cases::read("tests/answers.toml")
    }

    fn heard<R: Request>(request: &R, answers: Vec<Answered>) -> Heard<R::Answer> {
        let recordings = Recordings::new(answers);
        Heard(request.answer(&recordings).map_err(|refused| refused.to_string()), recordings.told())
    }
}

impl Query for Asking {
    type Rows = Vec<Vec<Value>>;

    fn rows(self, statements: &mut impl Fetches) -> Result<Vec<Vec<Value>>, StoreFailure> {
        statements.fetched(Sql::new("SELECT task, runs FROM overruns"), Vec::new())
    }
}

#[test]
fn a_recording_tells_what_was_asked_and_answers_with_what_was_recorded() -> Result<ExitCode, Failed> {
    let answers = Answers::of()?;
    let file = Location::from("/w/a.txt");
    let text = Text::new("said plainly".to_owned());
    let told = |line: &str| Shown::said(format_args!("{line}\n"));
    let files = Ok(["/w/a.txt", "/w/b.txt"].map(str::to_owned).to_vec());
    let rows = Ok(vec![vec![Value::Text("worker".to_owned()), Value::Integer(2)]]);
    let fetched = "fetch Statement { sql: Sql(\"SELECT task, runs FROM overruns\"), arguments: [] }";
    let deleting = Commit::of(Prepared::written("DELETE FROM overruns", Vec::new()))?;
    let committed = "commit Statement { sql: Sql(\"DELETE FROM overruns\"), arguments: [] }";
    let missed = answers.missing.clone();
    let [read, missing] =
        [answers.read.clone(), answers.missing].map(|filed| Answers::heard(&Read::new(file.clone()), filed));
    let from = Answers::heard(&ReadFrom::new(file.clone(), Size::new(2)), answers.read);
    let [idle, absent] = [answers.idled, missed].map(|filed| Answers::heard(&Idle::new(file.clone()), filed));
    let texts: List<Text> = List::new(file.clone(), Location::from("txt"));
    let Heard(listed, asked) = Answers::heard(&texts, answers.listed);
    let list = Heard(listed.map(|held| held.iter().map(ToString::to_string).collect::<Vec<String>>()), asked);
    let make = Answers::heard(&Make::new(file.clone()), answers.written.clone());
    let write = Answers::heard(&Write::new(file, text.clone()), answers.written);
    Passed::all([
        Passed::equal(&read, &Heard(Ok(text), told("read /w/a.txt"))),
        Passed::equal(&missing, &Heard(Err("read /w/a.txt: it does not exist".to_owned()), told("read /w/a.txt"))),
        Passed::equal(&from, &Heard(Ok(Bytes::from("said plainly")), told("read /w/a.txt from 2"))),
        Passed::equal(&idle, &Heard(Ok(Some(Elapsed::from(Timeout::new(60)))), told("idle /w/a.txt"))),
        Passed::equal(&absent, &Heard(Ok(None), told("idle /w/a.txt"))),
        Passed::equal(&list, &Heard(files, told("list /w/a.txt"))),
        Passed::equal(&make, &Heard(Ok(Written), told("make /w/a.txt"))),
        Passed::equal(&write, &Heard(Ok(Written), told("write /w/a.txt:\nsaid plainly"))),
        Passed::equal(&Answers::heard(&Fetch::new(Asking), answers.rows), &Heard(rows, told(fetched))),
        Passed::equal(
            &Answers::heard(&deleting, answers.committed),
            &Heard(Ok(store_ports::Written::changed(2)?), told(committed)),
        ),
    ])
}

#[test]
fn a_refusal_says_why_and_an_answer_to_something_else_is_no_answer() -> Result<ExitCode, Failed> {
    let recordings = Recordings::new(Answers::of()?.refused);
    let read = Read::new(Location::from("/w/a.txt"));
    let heard = [(); 3].map(|()| read.answer(&recordings).map_err(|refused| refused.to_string()));
    let unrecorded = "read /w/a.txt: nothing was recorded";
    Passed::equal(&heard, &["torn", unrecorded, unrecorded].map(|said| Err(said.to_owned())))
}

#[test]
fn calls_run_at_once_are_told_together_and_end_each_as_recorded() -> Result<ExitCode, Failed> {
    let recordings = Recordings::new(Answers::of()?.ran);
    let call = Call::new("echo", vec!["said".to_owned()], Location::from("/w"), Timeout::new(60));
    let ran = recordings.ran(&[call.clone(), call.clone(), call])?;
    let printed = |text: &str| Printed::new(text.to_owned());
    let ended = [Ran::Succeeded(printed("said")), Ran::Failed(printed("torn"), Complained::default()), Ran::Overdue];
    let line = "\n+60 echo said in /w";
    Passed::all([
        Passed::equal(&ran, &ended.into()),
        Passed::equal(&recordings.told(), &Shown::said(format_args!("run 3 at once{line}{line}{line}\n"))),
    ])
}
