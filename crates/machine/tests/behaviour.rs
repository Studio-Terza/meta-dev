use std::collections::BTreeMap;
use std::process::ExitCode;
use std::time::Duration;

use dispatch_ports::{Printed, Ran};
use file_ports::{Bytes, Kind, Location, Size, Stamp, Text};
use machine::{
    Absent, Answered, Append, Asked, Asking, Both, Commit, Driven, Edge, Ended, Fanned, Fetch, File, FileOf, Keyed,
    List, Lock, Make, Program, Read, ReadFrom, Refusal, Request, Spawn, Stat, State, Tail, Tape, Unlock, Unparsed,
    Unstored, Word, Write, Written,
};
use newtype::{Newtype, Wrapping};
use newtype_derive::Newtype;
use port_core::{Calls, Run};
use store_ports::{Argument, Prepared, Value};
use test_failure::{Failed, Passed};
use timer_ports::{Elapsed, Timeout, Wall};

const START: &str = "2026-12-02T00:00:00Z";
const TASK: &str = "worker";
const WRITES: &str = "INSERT OR IGNORE INTO overruns (task) VALUES (?1)";

#[derive(Debug, serde::Deserialize)]
struct Answers {
    read: Answered,
    missing: Answered,
    tailed: Answered,
    listed: Answered,
    kinded: Answered,
    written: Answered,
    after: Answered,
    committed: Answered,
    gathered: Answered,
    spanned: Answered,
}

#[derive(Debug)]
struct Single;

#[derive(Debug)]
struct Reading(Vec<Read>);

#[derive(Newtype, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Named(String);

#[derive(Debug, Default)]
struct Opening {
    held: BTreeMap<Named, Opened>,
    shut: BTreeMap<Named, Shut>,
}

#[derive(Newtype, Clone, Copy, Debug, PartialEq, Eq)]
struct Turns(u8);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Opened {
    turns: Turns,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Shut {
    turns: Turns,
}

impl Answers {
    fn of() -> Result<Answers, Failed> {
        test_failure::cases!("tests/answers.toml")
    }

    fn at() -> Result<Wall, Failed> {
        Wall::read(START).ok_or("the start is not a time".into())
    }

    fn ran(printed: Vec<Printed>) -> Answered {
        let each = printed.into_iter().map(|said| Ok(Ran::Succeeded(said))).collect();
        Answered::Ran(Elapsed::default(), each)
    }

    fn written() -> Commit {
        Commit::of(Prepared::written(WRITES, vec![Argument::Text(String::from(TASK))]))
    }
}

impl Edge<Word> for Opened {
    type Next = Shut;

    fn take(self, _: Word) -> Shut {
        Shut { turns: Turns::new(self.turns.inner().saturating_add(1)) }
    }
}

impl Keyed<Opened, Named> for Opening {
    fn taken(&mut self, key: &Named) -> Option<Opened> {
        self.held.remove(key)
    }

    fn placed(&mut self, key: Named, state: Opened) -> Named {
        self.held = self.held.clone().into_iter().chain([(key.clone(), state)]).collect();
        key
    }
}

impl Keyed<Shut, Named> for Opening {
    fn taken(&mut self, key: &Named) -> Option<Shut> {
        self.shut.remove(key)
    }

    fn placed(&mut self, key: Named, state: Shut) -> Named {
        self.shut = self.shut.clone().into_iter().chain([(key.clone(), state)]).collect();
        key
    }
}

impl Asking for Single {
    type Asks = Read;

    fn asks(&self) -> Read {
        Read(File::new(Location::from("/w/a.txt")))
    }
}

impl State for Single {
    type Next = Ended<Result<Text, Refusal>>;

    fn next(self, answer: Result<Text, Refusal>) -> Ended<Result<Text, Refusal>> {
        Ended(answer)
    }
}

impl Asking for Reading {
    type Asks = Vec<Read>;

    fn asks(&self) -> Vec<Read> {
        self.0.clone()
    }
}

impl State for Reading {
    type Next = Ended<Vec<Result<Text, Refusal>>>;

    fn next(self, answer: Vec<Result<Text, Refusal>>) -> Ended<Vec<Result<Text, Refusal>>> {
        Ended(answer)
    }
}

#[test]
fn a_run_with_no_store_open_refuses_every_fetch_and_commit_with_why() -> Result<ExitCode, Failed> {
    let at = Answers::at()?;
    let written = Answers::written();
    let statement = written.statements().first().cloned().ok_or("a batch asks for one statement")?;
    let Asked::Fetched(asked) = Fetch(statement).asked(at) else {
        return Err("a fetch asks the store for rows".into());
    };
    let run = Run::root();
    let store = run.port(Unstored);
    let unopened = String::from("cannot open the store: no store is open for this run");
    let fetched = store.ask(store_ports::Read(asked)).map_err(|unread| unread.to_string());
    let committed = store.ask(store_ports::Write(written)).map_err(|unwritten| unwritten.to_string());
    let asking = run.finish();
    Passed::all([
        Passed::equal(&fetched.map(|rows| rows.len()), &Err(unopened.clone())),
        Passed::equal(&committed.map(|rows| *rows.inner()), &Err(unopened)),
        Passed::equal(&asking.calls::<machine::Statement>(), &Calls::new(1)),
    ])
}

#[test]
fn every_file_request_asks_for_its_path_and_hears_what_the_answer_filed() -> Result<ExitCode, Failed> {
    let answers = Answers::of()?;
    let at = Answers::at()?;
    let file = File::new(Location::from("/w/a.txt"));
    let text = Text::new("said plainly".to_owned());
    Passed::all([
        Passed::equal(&Read(file.clone()).asked(at), &Asked::Read(file.clone())),
        Passed::equal(&Read(file.clone()).heard(&answers.read, at), &Ok(text.clone())),
        Passed::equal(&Read(file.clone()).heard(&answers.missing, at), &Err(Refusal::Missing)),
        Passed::equal(&ReadFrom(file.clone(), Size::new(2)).asked(at), &Asked::ReadFrom(file.clone(), Size::new(2))),
        Passed::equal(
            &ReadFrom(file.clone(), Size::new(2)).heard(&answers.read, at),
            &Ok(Bytes::new(b"said plainly".to_vec())),
        ),
        Passed::equal(&Stat(file.clone()).heard(&answers.kinded, at), &Kind::Directory),
        Passed::equal(&Stat(file.clone()).heard(&answers.missing, at), &Kind::Missing),
        Passed::equal(
            &List(file.clone()).heard(&answers.listed, at),
            &Ok(vec![File::new(Location::from("/w/a.txt")), File::new(Location::from("/w/b.txt"))]),
        ),
        Passed::equal(&List(file.clone()).heard(&answers.missing, at), &Err(Refusal::Missing)),
        Passed::equal(&Make(file.clone()).heard(&answers.written, at), &Ok(Written)),
        Passed::equal(&Write(file.clone(), text.clone()).heard(&answers.written, at), &Ok(Written)),
        Passed::equal(&Append(file.clone(), text).heard(&answers.missing, at), &Err(Refusal::Missing)),
        Passed::equal(&Lock(file.clone()).heard(&answers.written, at), &Ok(Written)),
        Passed::equal(&Unlock(file).heard(&answers.missing, at), &Err(Refusal::Missing)),
    ])
}

#[test]
fn a_file_says_what_it_holds_or_why_not_and_takes_only_that() -> Result<ExitCode, Failed> {
    let answers = Answers::of()?;
    let at = Answers::at()?;
    let argument = console_ports::Argument::new("/w/a.txt".into());
    let file = File::new(Location::from("/w/a.txt"));
    let read: FileOf<Timeout> = FileOf::from(&argument);
    let written: FileOf<u32> = FileOf::from(file.clone());
    Passed::all([
        Passed::equal(&read.clone().asked(at), &Asked::Read(file.clone())),
        Passed::equal(&read.heard(&answers.spanned, at), &Ok(Timeout::new(3))),
        Passed::equal(
            &read.heard(&answers.missing, at),
            &Err(Unparsed::Refused { file: file.clone(), said: Refusal::Missing }),
        ),
        Passed::equal(
            &read.heard(&answers.read, at),
            &Err(Unparsed::Unread { file: file.clone(), said: json_ports::Unread }),
        ),
        Passed::equal(&written.write(&3), &Ok(Write(file.clone(), Text::new("3".to_owned())))),
        Passed::equal(&written.append(&3), &Ok(Append(file, Text::new("3".to_owned())))),
    ])
}

#[test]
fn a_tail_hears_the_bytes_it_read_and_how_long_ago_the_file_was_born_and_touched() -> Result<ExitCode, Failed> {
    let answers = Answers::of()?;
    let at = Answers::at()?;
    let file = File::new(Location::from("/w/a.log"));
    let tail = Tail(file.clone(), Size::new(8), Timeout::new(3));
    let tailed = tail.heard(&answers.tailed, at);
    let aged = |stamp| tailed.as_ref().map(|read| Duration::from(read.aged.since(stamp)).as_secs());
    Passed::all([
        Passed::equal(&tail.asked(at), &Asked::Tailed(file, Size::new(8), Timeout::new(3))),
        Passed::equal(&tailed.as_ref().map(|read| read.bytes.clone()), &Ok(Bytes::new("the tail".into()))),
        Passed::equal(&aged(Stamp::Born), &Ok(180)),
        Passed::equal(&aged(Stamp::Touched), &Ok(60)),
        Passed::equal(
            &Tail(File::new(Location::from("/w/b.log")), Size::new(8), Timeout::new(3))
                .heard(&answers.missing, at)
                .is_err(),
            &true,
        ),
    ])
}

#[test]
fn a_spawn_hears_what_it_ran_how_long_it_took_and_when_it_ended() -> Result<ExitCode, Failed> {
    let answers = Answers::of()?;
    let at = Answers::at()?;
    let spawn = |named: &str| Spawn {
        program: Program::new("cargo".to_owned()),
        arguments: vec![Word::new(named.to_owned())],
        directory: File::new(Location::from("/w")),
    };
    let ran = Answers::ran(vec![Printed::new("one".to_owned()), Printed::new("two".to_owned())]);
    let spawned = spawn("test").heard(&answers.after, at);
    let fanned = Fanned(vec![spawn("one"), spawn("two")]).heard(&ran, at);
    let words: Vec<Vec<String>> = Fanned(vec![spawn("one"), spawn("two")])
        .asked(at)
        .calls()
        .iter()
        .map(|call| call.arguments().to_vec())
        .collect();
    let printed: Vec<Result<Ran, Refusal>> = fanned.iter().map(|each| each.ran.clone()).collect();
    Passed::all([
        Passed::equal(&spawned.ran, &Ok(Ran::Succeeded(Printed::default()))),
        Passed::equal(&Duration::from(spawned.took).as_secs(), &5),
        Passed::equal(&spawned.ended, &at),
        Passed::equal(&words, &vec![vec![String::from("one")], vec![String::from("two")]]),
        Passed::equal(
            &printed,
            &vec![
                Ok(Ran::Succeeded(Printed::new("one".to_owned()))),
                Ok(Ran::Succeeded(Printed::new("two".to_owned()))),
            ],
        ),
        Passed::equal(&ran.ran(), &Some(&Ran::Succeeded(Printed::new("one".to_owned())))),
        Passed::equal(&answers.written.ran(), &None),
        Passed::equal(&Duration::from(answers.written.took()).as_secs(), &0),
    ])
}

#[test]
fn asking_for_many_things_at_once_splits_the_answer_among_them() -> Result<ExitCode, Failed> {
    let answers = Answers::of()?;
    let at = Answers::at()?;
    let reads = vec![Read(File::new(Location::from("/w/a.txt"))), Read(File::new(Location::from("/w/b.txt")))];
    let said = |text: &str| Ok(Text::new(text.to_owned()));
    let both = Both(Read(File::new(Location::from("/w/a.txt"))), Read(File::new(Location::from("/w/b.txt"))));
    let Both(first, second) = both.heard(&answers.gathered, at);
    Passed::all([
        Passed::equal(&reads.heard(&answers.gathered, at), &vec![said("first"), said("second")]),
        Passed::equal(&reads.heard(&answers.read, at), &vec![said("said plainly"), Err(Refusal::Unrecorded)]),
        Passed::equal(&reads.asked(at).leaves().len(), &2),
        Passed::equal(&(first, second), &(said("first"), said("second"))),
        Passed::equal(
            &Some(Read(File::new(Location::from("/w/a.txt")))).heard(&answers.read, at),
            &Some(said("said plainly")),
        ),
        Passed::equal(&None::<Read>.heard(&answers.read, at), &None),
        Passed::equal(&None::<Read>.asked(at), &Asked::All(Vec::new())),
        Passed::equal(&answers.gathered.split(&[]).len(), &0),
    ])
}

#[test]
fn a_statement_is_captured_from_the_query_that_asks_it_and_replayed_into_its_rows() -> Result<ExitCode, Failed> {
    let answers = Answers::of()?;
    let at = Answers::at()?;
    let commit = Answers::written();
    let statement = commit.statements().first().cloned().ok_or("a batch asks for one statement")?;
    let rows = vec![vec![Value::Text(TASK.to_owned())]];
    let Asked::Committed(statements) = commit.asked(at) else {
        return Err("a commit asks the store to write its statements".into());
    };
    let Asked::Fetched(asked) = Fetch(statement.clone()).asked(at) else {
        return Err("a fetch asks the store for rows".into());
    };
    Passed::all([
        Passed::equal(&commit.statements().len(), &1),
        Passed::equal(&statements, &commit.statements().to_vec()),
        Passed::equal(&asked, &statement),
        Passed::equal(&Commit::of(Commit::from(statements)).statements().len(), &1),
        Passed::equal(&Fetch(statement.clone()).heard(&Answered::Rows(Ok(rows.clone())), at), &Ok(rows)),
        Passed::equal(&Fetch(statement).heard(&Answered::Rows(Ok(Vec::new())), at), &Ok(Vec::new())),
        Passed::equal(&commit.heard(&answers.committed, at), &Ok(store_ports::Written::new(2))),
        Passed::equal(&Commit::from(Vec::new()).statements().len(), &0),
    ])
}

#[test]
fn a_tape_plays_a_state_that_asks_for_nothing_without_spending_an_answer() -> Result<ExitCode, Failed> {
    let answers = Answers::of()?;
    let at = Answers::at()?;
    let recorded = [answers.read.clone(), answers.gathered];
    let idle = Single.driven(Tape::new(at, recorded.as_slice()));
    let nothing = Reading(Vec::new()).driven(Tape::new(at, recorded.as_slice()));
    let two = Reading(vec![Read(File::new(Location::from("/w/a.txt"))), Read(File::new(Location::from("/w/b.txt")))])
        .driven(Tape::new(at, recorded.get(1..).unwrap_or_default()));
    let said = |text: &str| Ok(Text::new(text.to_owned()));
    Passed::all([
        Passed::equal(&idle.ended, &Some(said("said plainly"))),
        Passed::equal(&idle.asked.len(), &1),
        Passed::equal(&nothing.ended, &Some(Vec::new())),
        Passed::equal(&nothing.asked.len(), &0),
        Passed::equal(&two.ended, &Some(vec![said("first"), said("second")])),
        Passed::equal(&two.asked.len(), &1),
        Passed::equal(&Reading(Vec::new()).driven(Tape::new(at, [].as_slice())).asked.len(), &0),
    ])
}

#[test]
fn a_keyed_collection_steps_the_state_it_holds_under_a_key_and_holds_nothing_absently() -> Result<ExitCode, Failed> {
    let key = Named::new("a-worker".to_owned());
    let said = || Word::new("said".to_owned());
    let mut opening = Opening::default();
    let unheld = <Opening as Keyed<Opened, Named>>::apply(&mut opening, key.clone(), said());
    let placed = <Opening as Keyed<Opened, Named>>::placed(&mut opening, key.clone(), Opened { turns: Turns::new(2) });
    let stepped = <Opening as Keyed<Opened, Named>>::apply(&mut opening, key.clone(), said());
    let absent = <Opening as Keyed<Absent, Named>>::taken(&mut opening, &key);
    let shut = Shut { turns: Turns::new(3) };
    Passed::all([
        Passed::equal(&unheld, &None),
        Passed::equal(&placed, &key),
        Passed::equal(&stepped, &Some(key.clone())),
        Passed::equal(&<Opening as Keyed<Shut, Named>>::taken(&mut opening, &key), &Some(shut)),
        Passed::equal(&absent, &Some(Absent)),
        Passed::equal(&Absent.opened(shut), &shut),
        Passed::equal(&Absent::closed(shut, key), &Absent),
    ])
}
