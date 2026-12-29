use std::cell::RefCell;
use std::collections::BTreeMap;
use std::process::ExitCode;
use std::slice::Iter;
use std::time::Duration;

use dispatch_ports::{Complained, Printed, Ran};
use file_ports::{Bytes, Kind, Location, Size, Text};
use machine::{
    Absent, Answered, Answerer, Append, Asked, Commit, Driven, Edge, Ended, Exhausted, Exit, Fanned, Fetch, File,
    FileOf, Keyed, List, Lock, Make, Program, Read, ReadFrom, Refusal, Request, Spawn, Stat, State, Tail, Tape, Unlock,
    Unparsed, Unstored, Word, Write, Written,
};
use newtype::{Newtype, Wrapping};
use newtype_derive::Newtype;
use pipeline::Measure;
use port_core::{Calls, Run};
use store_ports::{Argument, Prepared, Value};
use test_failure::{Failed, Passed};
use timer_ports::{Due, Elapsed, Timeout, Wall};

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
struct Recorder<'answers> {
    answers: RefCell<Iter<'answers, Answered>>,
    asked: RefCell<Vec<Asked>>,
}

#[derive(Debug)]
struct Single(Read);

#[derive(Debug)]
struct Reading(Vec<Read>);

#[derive(Newtype, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Named(String);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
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

    fn file(path: impl Into<Location>) -> File {
        File::new(path.into())
    }

    fn reads() -> [Read; 2] {
        ["/w/a.txt", "/w/b.txt"].map(|path| Read::new(Answers::file(path)))
    }
}

impl Recorder<'_> {
    fn of(answers: &[Answered]) -> Recorder<'_> {
        Recorder { answers: RefCell::new(answers.iter()), asked: RefCell::default() }
    }
}

impl Answerer for Recorder<'_> {
    fn answered(&self, asked: &Asked, _now: Wall) -> Result<Answered, Exhausted> {
        self.asked.borrow_mut().joining(vec![asked.clone()]);
        self.answers.borrow_mut().next().cloned().ok_or(Exhausted)
    }
}

impl Edge<Word> for Opened {
    type Next = Shut;

    fn take(self, _: Word) -> Shut {
        Shut { turns: Turns::new(self.turns.inner().saturating_add(1)) }
    }
}

impl Keyed<Opened, Named> for Opening {
    fn placed(self, key: Named, state: Opened) -> Opening {
        Opening { held: self.held.into_iter().chain([(key, state)]).collect(), ..self }
    }

    fn moved<I>(self, key: Named, input: I) -> Opening
    where
        Opened: Edge<I>,
        Opening: Keyed<<Opened as Edge<I>>::Next, Named>,
    {
        match self.held.get(&key).copied() {
            Some(state) => {
                let held = self.held.into_iter().filter(|(other, _state)| *other != key).collect();
                Keyed::placed(Opening { held, ..self }, key, state.take(input))
            }
            None => self,
        }
    }
}

impl Keyed<Shut, Named> for Opening {
    fn placed(self, key: Named, state: Shut) -> Opening {
        Opening { shut: self.shut.into_iter().chain([(key, state)]).collect(), ..self }
    }

    fn moved<I>(self, key: Named, input: I) -> Opening
    where
        Shut: Edge<I>,
        Opening: Keyed<<Shut as Edge<I>>::Next, Named>,
    {
        match self.shut.get(&key).copied() {
            Some(state) => {
                let shut = self.shut.into_iter().filter(|(other, _state)| *other != key).collect();
                Keyed::placed(Opening { shut, ..self }, key, state.take(input))
            }
            None => self,
        }
    }
}

impl Request for Single {
    type Answer = Result<Text, Refusal>;

    fn asked(&self, now: Wall) -> Asked {
        self.0.asked(now)
    }

    fn heard(&self, answered: &Answered, now: Wall) -> Result<Text, Refusal> {
        self.0.heard(answered, now)
    }
}

impl State for Single {
    type Next = Ended<Result<Text, Refusal>>;

    fn next(self, answer: Result<Text, Refusal>) -> Ended<Result<Text, Refusal>> {
        Ended::new(answer)
    }
}

impl Request for Reading {
    type Answer = Vec<Result<Text, Refusal>>;

    fn asked(&self, now: Wall) -> Asked {
        self.0.asked(now)
    }

    fn heard(&self, answered: &Answered, now: Wall) -> Vec<Result<Text, Refusal>> {
        self.0.heard(answered, now)
    }
}

impl State for Reading {
    type Next = Ended<Vec<Result<Text, Refusal>>>;

    fn next(self, answer: Vec<Result<Text, Refusal>>) -> Ended<Vec<Result<Text, Refusal>>> {
        Ended::new(answer)
    }
}

#[test]
fn a_run_with_no_store_open_refuses_every_fetch_and_commit_with_why() -> Result<ExitCode, Failed> {
    let at = Answers::at()?;
    let written = Answers::written();
    let statement = written.statements().first().cloned().ok_or("a batch asks for one statement")?;
    let Asked::Fetched(asked) = Fetch::new(statement).asked(at) else {
        return Err("a fetch asks the store for rows".into());
    };
    let run = Run::root();
    let store = run.port(Unstored);
    let unopened = String::from("cannot open the store: no store is open for this run");
    let fetched = store.ask(store_ports::Read::new(asked)).map_err(|unread| unread.to_string());
    let committed = store.ask(store_ports::Write::new(written)).map_err(|unwritten| unwritten.to_string());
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
    let file = Answers::file("/w/a.txt");
    let text = Text::new("said plainly".to_owned());
    let read = Read::new(file.clone());
    let from = ReadFrom::new(file.clone(), Size::new(2));
    let stat = Stat::new(file.clone());
    let list = List::new(file.clone());
    let write = Write::new(file.clone(), text.clone());
    let append = Append::new(file.clone(), text.clone());
    let lock = Lock::new(file.clone());
    Passed::all([
        Passed::equal(&read.asked(at), &Asked::Read(file.clone())),
        Passed::equal(&read.heard(&answers.read, at), &Ok(text)),
        Passed::equal(&read.heard(&answers.missing, at), &Err(Refusal::Missing)),
        Passed::equal(&from.asked(at), &Asked::ReadFrom(file.clone(), Size::new(2))),
        Passed::equal(&from.heard(&answers.read, at), &Ok(Bytes::new(b"said plainly".to_vec()))),
        Passed::equal(&stat.heard(&answers.kinded, at), &Kind::Directory),
        Passed::equal(&stat.heard(&answers.missing, at), &Kind::Missing),
        Passed::equal(
            &list.heard(&answers.listed, at),
            &Ok(vec![Answers::file("/w/a.txt"), Answers::file("/w/b.txt")]),
        ),
        Passed::equal(&list.heard(&answers.missing, at), &Err(Refusal::Missing)),
        Passed::equal(&Make::new(file.clone()).heard(&answers.written, at), &Ok(Written)),
        Passed::equal(&write.heard(&answers.written, at), &Ok(Written)),
        Passed::equal(&write.to_string(), &"/w/a.txt".to_owned()),
        Passed::equal(&append.heard(&answers.missing, at), &Err(Refusal::Missing)),
        Passed::equal(&append.to_string(), &"/w/a.txt".to_owned()),
        Passed::equal(&lock.heard(&answers.written, at), &Ok(Written)),
        Passed::equal(&lock.unlock(), &Unlock::new(file)),
        Passed::equal(&lock.unlock().heard(&answers.missing, at), &Err(Refusal::Missing)),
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
        Passed::equal(&written.to_string(), &"/w/a.txt".to_owned()),
        Passed::equal(&written.write(&3), &Ok(Write::new(file.clone(), Text::new("3".to_owned())))),
        Passed::equal(&written.append(&3), &Ok(Append::new(file, Text::new("3".to_owned())))),
    ])
}

#[test]
fn a_tail_hears_the_text_it_read_and_whether_the_file_has_been_quiet_past_a_limit() -> Result<ExitCode, Failed> {
    let answers = Answers::of()?;
    let at = Answers::at()?;
    let file = Answers::file("/w/a.log");
    let tail = Tail::new(file.clone(), Size::new(8), Timeout::new(3));
    let tailed = tail.heard(&answers.tailed, at)?;
    Passed::all([
        Passed::equal(&tail.asked(at), &Asked::Tailed(file, Size::new(8), Timeout::new(3))),
        Passed::equal(&tailed.text(), &Ok(Text::new("the tail".to_owned()))),
        Passed::equal(&tailed.due(Timeout::new(61)), &Due::Pending),
        Passed::equal(&tailed.due(Timeout::new(60)), &Due::Passed),
        Passed::equal(&tail.heard(&answers.missing, at), &Err(Refusal::Missing)),
    ])
}

#[test]
fn a_spawn_hears_what_it_ran_how_long_it_took_and_when_it_ended() -> Result<ExitCode, Failed> {
    let answers = Answers::of()?;
    let at = Answers::at()?;
    let spawn = |named: &str| {
        let words = vec![Word::new(named.to_owned())];
        Spawn::new(Program::new("cargo".to_owned()), words, Answers::file("/w"))
    };
    let ran = Answers::ran(vec![Printed::new("one".to_owned()), Printed::new("two".to_owned())]);
    let failing = Ran::Failed(Printed::default(), Complained::default());
    let mixed = Answered::Ran(Elapsed::default(), vec![Ok(failing), Err(Refusal::Missing), Ok(Ran::Overdue)]);
    let spawned = spawn("test").heard(&answers.after, at)?;
    let spent = |start| spawned.spent(start).map(|took| Duration::from(took).as_secs());
    let fanned = Fanned::new(vec![spawn("one"), spawn("two"), spawn("three")]);
    let words: Vec<Vec<String>> = fanned.asked(at).calls().iter().map(|call| call.arguments().to_vec()).collect();
    let exits = fanned.heard(&mixed, at).into_iter().map(|each| each.map(|one| one.exit())).collect::<Vec<_>>();
    let named = |word: &str| vec![word.to_owned()];
    Passed::all([
        Passed::equal(&spawned.exit(), &Exit::Passed),
        Passed::equal(&spent(None), &Some(5)),
        Passed::equal(&spent(Some(at)), &Some(0)),
        Passed::equal(&spent(Some(at.after(Elapsed::from(Duration::from_secs(1))))), &None),
        Passed::equal(&words, &vec![named("one"), named("two"), named("three")]),
        Passed::equal(&exits, &vec![Ok(Exit::Failed), Err(Refusal::Missing), Ok(Exit::Failed)]),
        Passed::equal(&ran.ran(), &Some(&Ran::Succeeded(Printed::new("one".to_owned())))),
        Passed::equal(&answers.written.ran(), &None),
        Passed::equal(&Duration::from(answers.written.took()).as_secs(), &0),
    ])
}

#[test]
fn asking_for_many_things_at_once_splits_the_answer_among_them() -> Result<ExitCode, Failed> {
    let answers = Answers::of()?;
    let at = Answers::at()?;
    let [one, two] = Answers::reads();
    let idle = Asked::All(Vec::new());
    let split = answers.gathered.split(&[idle, one.asked(at), Asked::All(vec![two.asked(at)])]);
    let filed = |text: &str| Answered::Filed(Ok(Bytes::from(text)));
    let reads = Vec::from(Answers::reads());
    let said = |text: &str| Ok(Text::new(text.to_owned()));
    Passed::all([
        Passed::equal(&reads.heard(&answers.gathered, at), &vec![said("first"), said("second")]),
        Passed::equal(&reads.heard(&answers.read, at), &vec![said("said plainly"), Err(Refusal::Unrecorded)]),
        Passed::equal(&reads.asked(at).leaves().len(), &2),
        Passed::equal(&split, &vec![Answered::idle(), filed("first"), Answered::All(vec![filed("second")])]),
        Passed::equal(&Some(one).heard(&answers.read, at), &Some(said("said plainly"))),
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
    let fetch = Fetch::new(statement.clone());
    let Asked::Fetched(asked) = fetch.asked(at) else {
        return Err("a fetch asks the store for rows".into());
    };
    Passed::all([
        Passed::equal(&commit.statements().len(), &1),
        Passed::equal(&statements, &commit.statements().to_vec()),
        Passed::equal(&asked, &statement),
        Passed::equal(&Commit::of(Commit::from(statements)).statements().len(), &1),
        Passed::equal(&fetch.heard(&Answered::Rows(Ok(rows.clone())), at), &Ok(rows)),
        Passed::equal(&fetch.heard(&Answered::Rows(Ok(Vec::new())), at), &Ok(Vec::new())),
        Passed::equal(&commit.heard(&answers.committed, at), &Ok(store_ports::Written::new(2))),
        Passed::equal(&Commit::from(Vec::new()).statements().len(), &0),
    ])
}

#[test]
fn a_tape_plays_a_state_that_asks_for_nothing_without_spending_an_answer() -> Result<ExitCode, Failed> {
    let answers = Answers::of()?;
    let at = Answers::at()?;
    let held = [answers.read, answers.gathered];
    let recorder = Recorder::of(&held);
    let single = || Single(Read::new(Answers::file("/w/a.txt")));
    let one = single().driven(Tape::new(at, &recorder));
    let nothing = Reading(Vec::new()).driven(Tape::new(at, &recorder));
    let two = Reading(Vec::from(Answers::reads())).driven(Tape::new(at, &recorder));
    let unanswered = single().driven(Tape::new(at, &recorder));
    let [first, second] = Answers::reads().map(|read| read.asked(at));
    let said = |text: &str| Ok(Text::new(text.to_owned()));
    Passed::all([
        Passed::equal(&one, &Ok(said("said plainly"))),
        Passed::equal(&nothing, &Ok(Vec::new())),
        Passed::equal(&two, &Ok(vec![said("first"), said("second")])),
        Passed::equal(&unanswered, &Err(Exhausted)),
        Passed::equal(
            &recorder.asked.into_inner(),
            &vec![first.clone(), Asked::All(vec![first.clone(), second]), first],
        ),
    ])
}

#[test]
fn a_keyed_collection_steps_the_state_it_holds_under_a_key_and_holds_nothing_absently() -> Result<ExitCode, Failed> {
    let key = Named::new("a-worker".to_owned());
    let said = || Word::new("said".to_owned());
    let unheld = Keyed::<Opened, Named>::moved(Opening::default(), key.clone(), said());
    let placed = Opening::default().placed(key.clone(), Opened { turns: Turns::new(2) });
    let stepped = Keyed::<Opened, Named>::moved(placed, key.clone(), said());
    let shut = Shut { turns: Turns::new(3) };
    let held = Opening { shut: BTreeMap::from([(key.clone(), shut)]), ..Opening::default() };
    Passed::all([
        Passed::equal(&unheld, &Opening::default()),
        Passed::equal(&stepped, &held),
        Passed::equal(&held.clone().placed(key.clone(), Absent), &held),
        Passed::equal(&Absent.opened(shut), &shut),
        Passed::equal(&Absent::closed(shut, key), &Absent),
    ])
}
