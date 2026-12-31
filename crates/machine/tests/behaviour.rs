use std::process::ExitCode;

use console_ports::{Argument, Shown};
use file_ports::{Bytes, Location, Root, Size, Text};
use machine::{
    Commit, Crew, Driven, Ended, Fetch, FileOf, Idle, List, Make, Read, ReadFrom, Refusal, Request, State, Unparsed,
    Unstored, Write, Written,
};
use newtype::Newtype;
use recordings::{Answered, Recordings};
use store_ports::{Argument as Bound, Fetches, Prepared, Query, Sql, StoreFailure, Value};
use test_failure::{Failed, Passed};
use timer_ports::{Elapsed, Timeout};

const TASK: &str = "worker";
const READS: &str = "SELECT task FROM overruns";
const WRITES: &str = "INSERT OR IGNORE INTO overruns (task) VALUES (?1)";

#[derive(json_derive::Foreign, Debug, serde::Deserialize)]
struct Answers {
    read: Vec<Answered>,
    missing: Vec<Answered>,
    refused: Vec<Answered>,
    idled: Vec<Answered>,
    listed: Vec<Answered>,
    written: Vec<Answered>,
    rows: Vec<Answered>,
    committed: Vec<Answered>,
    gathered: Vec<Answered>,
    spanned: Vec<Answered>,
}

#[derive(Clone, Copy, Debug)]
struct Asking;

#[derive(Debug)]
struct Reading(Vec<Read>);

impl Answers {
    fn of() -> Result<Answers, Failed> {
        test_failure::cases!("tests/answers.toml")
    }

    fn written() -> Commit {
        Commit::of(Prepared::written(WRITES, [Ok(Bound::Text(String::from(TASK)))]))
    }

    fn heard<R: Request>(request: &R, answers: &[Answered]) -> R::Answer {
        request.answer(&Recordings::new(answers.to_vec()))
    }

    fn told<R: Request>(request: &R, answers: &[Answered]) -> Shown {
        let recordings = Recordings::new(answers.to_vec());
        let _answered = request.answer(&recordings);
        recordings.told()
    }
}

impl Query for Asking {
    type Rows = Vec<Vec<Value>>;

    fn rows(self, statements: &mut impl Fetches) -> Result<Vec<Vec<Value>>, StoreFailure> {
        statements.fetched(Sql::new(READS), Vec::new())
    }
}

impl Request for Reading {
    type Answer = Vec<Result<Text, Refusal>>;

    fn answer(&self, answers: &impl machine::Answerer) -> Self::Answer {
        self.0.answer(answers)
    }
}

impl State for Reading {
    type Next = Ended<Vec<Result<Text, Refusal>>>;

    fn next(self, answer: Vec<Result<Text, Refusal>>) -> Self::Next {
        Ended::new(answer)
    }
}

#[test]
fn a_crew_asks_the_disk_and_the_store_what_a_state_asks_it() -> Result<ExitCode, Failed> {
    let crew = Crew::new(Unstored);
    let scratch = tempfile::tempdir()?;
    let at = |name: &str| Location::from(scratch.path()).join(name);
    let (file, absent) = (at("made/said.txt"), at("absent"));
    let text = Text::new("said plainly".to_owned());
    let unopened = || Refusal::said("cannot open the store: no store is open for this run");
    let missing = Err(Refusal::Missing);
    Passed::all([
        Passed::equal(&Make::new(at("made")).answer(&crew), &Ok(Written)),
        Passed::equal(&Write::new(file.clone(), text.clone()).answer(&crew), &Ok(Written)),
        Passed::equal(
            &Reading(vec![Read::new(file.clone()), Read::new(absent.clone())]).driven(&crew),
            &vec![Ok(text), missing],
        ),
        Passed::equal(&ReadFrom::new(file.clone(), Size::new(5)).answer(&crew), &Ok(Bytes::from("plainly"))),
        Passed::equal(&List::new(Root::from(at("made"))).answer(&crew), &Ok(vec![file.clone()])),
        Passed::equal(&Idle::new(file).answer(&crew).map(|quiet| quiet < Elapsed::from(Timeout::new(60))), &Ok(true)),
        Passed::equal(&Idle::new(absent).answer(&crew), &Err(Refusal::Missing)),
        Passed::equal(&Fetch::new(Asking).answer(&crew), &Err(unopened())),
        Passed::equal(&Answers::written().answer(&crew), &Err(unopened())),
    ])
}

#[test]
fn a_refusal_says_why_and_an_answer_to_something_else_is_no_answer() -> Result<ExitCode, Failed> {
    let refused = Answers::of()?.refused;
    let reads = vec![Read::new(Location::from("/w/a.txt")); 3];
    let unrecorded = || Err(Refusal::Unrecorded);
    let heard = Answers::heard(&reads, &refused);
    Passed::equal(&heard, &vec![Err(Refusal::said("torn")), unrecorded(), unrecorded()])
}

#[test]
fn every_file_request_asks_for_its_path_and_hears_what_the_answer_filed() -> Result<ExitCode, Failed> {
    let answers = Answers::of()?;
    let file = Location::from("/w/a.txt");
    let text = Text::new("said plainly".to_owned());
    let read = Read::new(file.clone());
    let from = ReadFrom::new(file.clone(), Size::new(2));
    let idle = Idle::new(file.clone());
    let list = List::new(Root::from(file.clone()));
    let write = Write::new(file.clone(), text.clone());
    let make = Make::new(file.clone());
    let told = |line: &str| Shown::said(format_args!("{line}\n"));
    Passed::all([
        Passed::equal(&Answers::told(&list, &answers.listed), &told("list /w/a.txt")),
        Passed::equal(&Answers::told(&make, &answers.written), &told("make /w/a.txt")),
        Passed::equal(&Answers::told(&write, &answers.written), &told("write /w/a.txt:\nsaid plainly")),
        Passed::equal(&Answers::told(&read, &answers.read), &told("read /w/a.txt")),
        Passed::equal(&Answers::told(&from, &answers.read), &told("read /w/a.txt from 2")),
        Passed::equal(&Answers::told(&idle, &answers.idled), &told("idle /w/a.txt")),
        Passed::equal(&Answers::heard(&read, &answers.read), &Ok(text)),
        Passed::equal(&Answers::heard(&from, &answers.read), &Ok(Bytes::from("said plainly"))),
        Passed::equal(&Answers::heard(&idle, &answers.idled), &Ok(Elapsed::from(Timeout::new(60)))),
        Passed::equal(&Answers::heard(&list, &answers.listed), &Ok(vec![file, Location::from("/w/b.txt")])),
        Passed::equal(&Answers::heard(&write, &answers.written), &Ok(Written)),
        Passed::equal(&write.to_string(), &"/w/a.txt".to_owned()),
    ])
}

#[test]
fn a_file_says_what_it_holds_or_why_not_and_takes_only_that() -> Result<ExitCode, Failed> {
    let answers = Answers::of()?;
    let file = Location::from("/w/a.txt");
    let read: FileOf<Timeout> = FileOf::from(&Argument::new("/w/a.txt".into()));
    let written: FileOf<u32> = FileOf::from(file.clone());
    let refused = Unparsed::Refused { file: file.clone(), said: Refusal::Missing };
    let unread = Unparsed::Unread { file: file.clone(), said: json_ports::Unread };
    Passed::all([
        Passed::equal(&Answers::told(&read.clone(), &answers.spanned), &Shown::said("read /w/a.txt\n")),
        Passed::equal(&Answers::heard(&read, &answers.spanned), &Ok(Timeout::new(3))),
        Passed::equal(&Answers::heard(&read, &answers.missing), &Err(refused)),
        Passed::equal(&Answers::heard(&read, &answers.read), &Err(unread)),
        Passed::equal(&written.to_string(), &"/w/a.txt".to_owned()),
        Passed::equal(&written.write(&3), &Ok(Write::new(file, Text::new("3".to_owned())))),
    ])
}

#[test]
fn asking_for_many_things_at_once_answers_each_in_its_turn() -> Result<ExitCode, Failed> {
    let answers = Answers::of()?;
    let reads = ["/w/a.txt", "/w/b.txt"].map(|path| Read::new(Location::from(path)));
    let [one, _two] = reads.clone();
    let said = |text: &str| Ok(Text::new(text.to_owned()));
    Passed::all([
        Passed::equal(&Answers::heard(&Vec::from(reads), &answers.gathered), &vec![said("first"), said("second")]),
        Passed::equal(&Answers::heard(&Some(one), &answers.read), &Some(said("said plainly"))),
        Passed::equal(&Answers::told(&None::<Read>, &answers.read), &Shown::default()),
    ])
}

#[test]
fn a_statement_is_captured_from_the_query_that_asks_it_and_replayed_into_its_rows() -> Result<ExitCode, Failed> {
    let answers = Answers::of()?;
    let commit = Answers::written();
    let rows = vec![vec![Value::Text(TASK.to_owned())]];
    let fetch = Fetch::new(Asking);
    let fetched = format!("fetch Statement {{ sql: Sql({READS:?}), arguments: [] }}\n");
    let committed = format!("commit Statement {{ sql: Sql({WRITES:?}), arguments: [Text({TASK:?})] }}\n");
    Passed::all([
        Passed::equal(&Answers::told(&fetch, &answers.rows), &Shown::said(fetched)),
        Passed::equal(&Answers::told(&commit, &answers.committed), &Shown::said(committed)),
        Passed::equal(&Commit::of(commit.clone()), &commit),
        Passed::equal(&Answers::heard(&fetch, &answers.rows), &Ok(rows)),
        Passed::equal(&Answers::heard(&fetch, &answers.missing), &Err(Refusal::Missing)),
        Passed::equal(&Answers::heard(&commit, &answers.committed), &Ok(store_ports::Written::changed(2)?)),
    ])
}
