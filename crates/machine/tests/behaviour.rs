use std::process::ExitCode;

use console_ports::{Argument, Shown};
use dispatch_ports::{Call, Printed, Ran};
use file_ports::{Bytes, Location, Naming, Size, Text};
use machine::{
    Called, Commit, Crew, Driven, Ended, Fanned, Fetch, FileOf, Idle, List, Make, Read, ReadFrom, Refusal, Request,
    State, Unstored, Write, Written,
};
use newtype::Newtype;
use recordings::{Answered, Recordings};
use store_ports::{Argument as Bound, Fetches, Prepared, Query, Sql, StoreFailure, Value};
use test_failure::{Failed, Passed};
use timer_ports::{Elapsed, Timeout};

const TASK: &str = "worker";
const READS: &str = "SELECT task FROM overruns";
const WRITES: &str = "INSERT OR IGNORE INTO overruns (task) VALUES (?1)";
const UNOPENED: &str = "cannot open the store: no store is open for this run";

#[derive(json_derive::Foreign, Debug, serde::Deserialize)]
struct Answers {
    read: Vec<Answered>,
    missing: Vec<Answered>,
    rows: Vec<Answered>,
    committed: Vec<Answered>,
    gathered: Vec<Answered>,
    spanned: Vec<Answered>,
}

#[derive(Clone, Copy, Debug)]
struct Asking;

#[derive(Debug)]
struct Echoed(Text);

#[derive(Debug)]
struct Reading(Vec<Read>);

impl Answers {
    fn of() -> Result<Answers, Failed> {
        test_failure::Cases::read("tests/answers.toml")
    }

    fn written() -> Result<Commit, StoreFailure> {
        Commit::of(Prepared::written(WRITES, vec![Bound::Text(String::from(TASK))]))
    }

    fn heard<R: Request>(request: &R, answers: &[Answered]) -> Result<R::Answer, String> {
        request.answer(&Recordings::new(answers.to_vec())).map_err(|refused| refused.to_string())
    }

    fn told<R: Request>(request: &R, answers: &[Answered]) -> Result<Shown, Refusal> {
        let recordings = Recordings::new(answers.to_vec());
        request.answer(&recordings).map(|_answered| recordings.told())
    }
}

impl Query for Asking {
    type Rows = Vec<Vec<Value>>;

    fn rows(self, statements: &mut impl Fetches) -> Result<Vec<Vec<Value>>, StoreFailure> {
        statements.fetched(Sql::new(READS), Vec::new())
    }
}

impl Called for Echoed {
    type Answer = Ran;

    fn call(&self) -> Call {
        Call::new("echo", vec![self.0.to_string()], Location::from("/"), Timeout::new(60))
    }

    fn read(ran: Ran) -> Result<Ran, Refusal> {
        Ok(ran)
    }
}

impl Request for Reading {
    type Answer = Vec<Text>;

    fn answer(&self, answers: &impl machine::Answerer) -> Result<Vec<Text>, Refusal> {
        self.0.answer(answers)
    }
}

impl State for Reading {
    type Failure = Refusal;
    type Next = Ended<Vec<Text>>;

    fn next(self, read: Vec<Text>) -> Result<Ended<Vec<Text>>, Refusal> {
        Ok(Ended(read))
    }
}

#[test]
fn a_crew_asks_the_disk_and_the_store_what_a_state_asks_it() -> Result<ExitCode, Failed> {
    let crew = Crew::new(Unstored);
    let scratch = tempfile::tempdir()?;
    let at = |name: &str| Location::from(scratch.path()).join(name);
    let (file, absent) = (at("made/said.txt"), at("absent"));
    let text = Text::new("said plainly".to_owned());
    let refused = |refusal: Refusal| refusal.to_string();
    let unread = format!("{}: No such file or directory (os error 2)", absent.display());
    let ran = |printed: &str| Ran::Succeeded(Printed::new(printed.to_owned()));
    let listed = |extension: &str| -> Result<Vec<String>, Refusal> {
        let list: List<Timeout> = List::new(at("made"), Location::from(extension));
        Ok(list.answer(&crew)?.iter().map(ToString::to_string).collect())
    };
    Passed::all([
        Passed::equal(&Make::new(at("made")).answer(&crew)?, &Written),
        Passed::equal(&Write::new(file.clone(), text.clone()).answer(&crew)?, &Written),
        Passed::equal(&Write::new(file.clone(), text.clone()).to_string(), &file.display().to_string()),
        Passed::equal(
            &Fanned::new(["one", "two"].map(|said| Echoed(Text::new(said.to_owned()))).into()).answer(&crew)?,
            &["one\n", "two\n"].map(ran).into(),
        ),
        Passed::equal(&Reading(vec![Read::new(file.clone())]).driven(&crew)?, &vec![text]),
        Passed::equal(&Reading(vec![Read::new(absent.clone())]).driven(&crew).map_err(refused), &Err(unread)),
        Passed::equal(&ReadFrom::new(file.clone(), Size::new(5)).answer(&crew)?, &Bytes::from("plainly")),
        Passed::equal(&listed("txt")?, &vec![file.display().to_string()]),
        Passed::equal(&listed("md")?, &Vec::new()),
        Passed::equal(
            &Idle::new(file).answer(&crew)?.map(|quiet| quiet < Elapsed::from(Timeout::new(60))),
            &Some(true),
        ),
        Passed::equal(&Idle::new(absent).answer(&crew)?, &None),
        Passed::equal(&Fetch::new(Asking).answer(&crew).map_err(refused), &Err(UNOPENED.to_owned())),
        Passed::equal(&Answers::written()?.answer(&crew).map_err(refused), &Err(UNOPENED.to_owned())),
    ])
}

#[test]
fn a_file_says_what_it_holds_or_why_not_and_takes_only_that() -> Result<ExitCode, Failed> {
    let answers = Answers::of()?;
    let file = Location::from("/w/a.txt");
    let read: FileOf<Timeout> = FileOf::from(&Argument::new("/w/a.txt".into()));
    let written: FileOf<u32> = FileOf::from(file.clone());
    let unspelled = "said plainly".parse::<Timeout>().map_err(|unread| format!("/w/a.txt: {unread}"));
    Passed::all([
        Passed::equal(&Answers::told(&read.clone(), &answers.spanned)?, &Shown::said("read /w/a.txt\n")),
        Passed::equal(&Answers::heard(&read, &answers.spanned), &Ok(Timeout::new(3))),
        Passed::equal(
            &Answers::heard(&read, &answers.missing),
            &Err("read /w/a.txt: it does not exist".to_owned()),
        ),
        Passed::equal(&Answers::heard(&read, &answers.read), &unspelled),
        Passed::equal(&written.to_string(), &"/w/a.txt".to_owned()),
        Passed::equal(&written.called(Naming::Stem), &Some(Text::new("a".to_owned()))),
        Passed::equal(&written.after(Size::new(2)), &ReadFrom::new(file.clone(), Size::new(2))),
        Passed::equal(&written.write(&3), &Ok(Write::new(file, Text::new("3".to_owned())))),
    ])
}

#[test]
fn asking_for_many_things_at_once_answers_each_in_its_turn_or_says_the_first_refusal() -> Result<ExitCode, Failed> {
    let answers = Answers::of()?;
    let reads = ["/w/a.txt", "/w/b.txt"].map(|path| Read::new(Location::from(path)));
    let [one, _two] = reads.clone();
    let many = Vec::from(reads);
    let said = |text: &str| Text::new(text.to_owned());
    Passed::all([
        Passed::equal(&Answers::heard(&many, &answers.gathered), &Ok(vec![said("first"), said("second")])),
        Passed::equal(
            &Answers::heard(&many, &answers.read),
            &Err("read /w/b.txt: nothing was recorded".to_owned()),
        ),
        Passed::equal(&Answers::heard(&Some(one), &answers.read), &Ok(Some(said("said plainly")))),
        Passed::equal(&Answers::told(&None::<Read>, &answers.read)?, &Shown::default()),
    ])
}

#[test]
fn a_statement_is_captured_from_the_query_that_asks_it_and_replayed_into_its_rows() -> Result<ExitCode, Failed> {
    let answers = Answers::of()?;
    let commit = Answers::written()?;
    let rows = vec![vec![Value::Text(TASK.to_owned())]];
    let fetch = Fetch::new(Asking);
    let fetched = format!("fetch Statement {{ sql: Sql({READS:?}), arguments: [] }}\n");
    let committed = format!("commit Statement {{ sql: Sql({WRITES:?}), arguments: [Text({TASK:?})] }}\n");
    Passed::all([
        Passed::equal(&Answers::told(&fetch, &answers.rows)?, &Shown::said(fetched)),
        Passed::equal(&Answers::told(&commit, &answers.committed)?, &Shown::said(committed)),
        Passed::equal(&Commit::of(commit.clone())?, &commit),
        Passed::equal(&Answers::heard(&fetch, &answers.rows), &Ok(rows)),
        Passed::equal(&Answers::heard(&commit, &answers.committed), &Ok(store_ports::Written::changed(2)?)),
    ])
}
