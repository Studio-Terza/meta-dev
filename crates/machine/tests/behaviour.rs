use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::process::{Command, ExitCode};
use std::slice::Iter;
use std::time::Duration;

use console_ports::{Process, Shown};
use dispatch_ports::{Call, Complained, Printed, Ran, SystemShell};
use file_ports::{Bytes, Kind, Location, Root, Size, Text};
use machine::{
    Absent, Answered, Answerer, Append, Asked, Commit, Crew, Driven, Edge, Ended, Exhausted, Exit, Fanned, Fetch,
    FileOf, Hearing, Keyed, List, Lock, Make, Played, Program, Read, ReadFrom, Refusal, Request, Say, Spawn, Stat,
    State, Tail, Tape, Unlock, Unparsed, Unstored, Word, Write, Written,
};
use newtype::{Newtype, Wrapping};
use newtype_derive::Newtype;
use pipeline::Measure;
use port_core::Run;
use store_ports::{Argument, Prepared, Value};
use test_failure::{Failed, Passed};
use timer_ports::{Due, Elapsed, Pause, SystemClock, Timeout, Wall};

const START: &str = "2026-12-02T00:00:00Z";
const TASK: &str = "worker";
const WRITES: &str = "INSERT OR IGNORE INTO overruns (task) VALUES (?1)";

#[derive(Debug, serde::Deserialize)]
struct Answers {
    read: Vec<Answered>,
    missing: Vec<Answered>,
    tailed: Vec<Answered>,
    listed: Vec<Answered>,
    kinded: Vec<Answered>,
    written: Vec<Answered>,
    after: Vec<Answered>,
    committed: Vec<Answered>,
    gathered: Vec<Answered>,
    spanned: Vec<Answered>,
}

#[derive(Debug)]
struct Recorder<'answers> {
    answers: RefCell<Iter<'answers, Vec<Answered>>>,
    asked: RefCell<Vec<Asked>>,
}

#[derive(Debug)]
struct Single(Read);

#[derive(Debug)]
struct Reading(Vec<Read>);

#[derive(Debug)]
struct Resting(Pause);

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

    fn written() -> Commit {
        Commit::of(Prepared::written(WRITES, vec![Argument::Text(String::from(TASK))]))
    }

    fn reads() -> [Read; 2] {
        ["/w/a.txt", "/w/b.txt"].map(|path| Read::new(Location::from(path)))
    }
}

impl Recorder<'_> {
    fn of(answers: &[Vec<Answered>]) -> Recorder<'_> {
        Recorder { answers: RefCell::new(answers.iter()), asked: RefCell::default() }
    }
}

impl Answerer for Recorder<'_> {
    fn answered(&self, asked: &[Asked], _now: Wall) -> Result<Vec<Answered>, Exhausted> {
        self.asked.borrow_mut().joining(asked.to_vec());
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

    fn asked(&self, now: Wall) -> Vec<Asked> {
        self.0.asked(now)
    }

    fn heard(&self, answered: &[Answered], now: Wall) -> Result<Text, Refusal> {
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

    fn asked(&self, now: Wall) -> Vec<Asked> {
        self.0.asked(now)
    }

    fn heard(&self, answered: &[Answered], now: Wall) -> Vec<Result<Text, Refusal>> {
        self.0.heard(answered, now)
    }
}

impl State for Reading {
    type Next = Ended<Vec<Result<Text, Refusal>>>;

    fn next(self, answer: Vec<Result<Text, Refusal>>) -> Ended<Vec<Result<Text, Refusal>>> {
        Ended::new(answer)
    }
}

impl Request for Resting {
    type Answer = Wall;

    fn asked(&self, now: Wall) -> Vec<Asked> {
        self.0.asked(now)
    }

    fn heard(&self, answered: &[Answered], now: Wall) -> Wall {
        self.0.heard(answered, now)
    }
}

impl State for Resting {
    type Next = Ended<Wall>;

    fn next(self, rested: Wall) -> Ended<Wall> {
        Ended::new(rested)
    }
}

#[test]
fn a_crew_answers_each_thing_a_state_asks_from_the_port_it_is_asked_of() -> Result<ExitCode, Failed> {
    let run = Run::root();
    let played = {
        let (clock, shell) = (run.port(SystemClock), run.port(SystemShell));
        let (console, store) = (run.port(Process), run.port(Unstored));
        let crew = Crew::new(&clock, &shell, &console, &file_ports::Absent, &store);
        let one = crew.played(|tape| Single(Read::new(Location::from("/w/a.txt"))).driven(tape));
        let two = crew.played(|tape| Reading(Vec::from(Answers::reads())).driven(tape));
        (one, two)
    };
    let missing = || Err(Refusal::Missing);
    Passed::equal(&played, &(Played::Out(missing()), Played::Out(vec![missing(), missing()])))
}

#[test]
fn a_tape_s_clock_moves_on_by_the_time_each_answer_took() -> Result<ExitCode, Failed> {
    let at = Answers::at()?;
    let three = Elapsed::from(Duration::from_secs(3));
    let held = [vec![Answered::Waited(three)]];
    let recorder = Recorder::of(&held);
    let rested = Resting(Pause::new(3)).driven(Tape::new(at, &recorder));
    Passed::all([
        Passed::equal(&rested, &Played::Out(at.after(three))),
        Passed::equal(&recorder.asked.into_inner(), &vec![Asked::Paused(Pause::new(3))]),
        Passed::equal(&Say::new(Shown::said("a line")).asked(at), &vec![Asked::Said(Shown::said("a line"))]),
    ])
}

#[test]
fn a_run_with_no_store_open_refuses_every_fetch_and_commit_with_why() -> Result<ExitCode, Failed> {
    let at = Answers::at()?;
    let written = Answers::written();
    let Some(Asked::Committed(statements)) = written.asked(at).into_iter().next() else {
        return Err("a commit asks the store to write its statements".into());
    };
    let [statement] = statements.try_into().map_err(|_statements| "a batch asks for one statement")?;
    let run = Run::root();
    let store = run.port(Unstored);
    let unopened = String::from("cannot open the store: no store is open for this run");
    let fetched = store.ask(store_ports::Read::new(statement)).map_err(|unread| unread.to_string());
    let committed = store.ask(store_ports::Write::new(written)).map_err(|unwritten| unwritten.to_string());
    let asking = run.finish();
    Passed::all([
        Passed::equal(&fetched.map(|rows| rows.len()), &Err(unopened.clone())),
        Passed::equal(&committed.map(|rows| *rows.inner()), &Err(unopened)),
        Passed::equal(asking.to_string().as_str(), "machine::statement::Commit 1, machine::statement::Statement 1"),
    ])
}

#[test]
fn every_file_request_asks_for_its_path_and_hears_what_the_answer_filed() -> Result<ExitCode, Failed> {
    let answers = Answers::of()?;
    let at = Answers::at()?;
    let file = Location::from("/w/a.txt");
    let text = Text::new("said plainly".to_owned());
    let read = Read::new(file.clone());
    let from = ReadFrom::new(file.clone(), Size::new(2));
    let stat = Stat::new(file.clone());
    let list = List::new(Root::from(file.clone()));
    let write = Write::new(file.clone(), text.clone());
    let append = Append::new(file.clone(), text.clone());
    let lock = Lock::new(file.clone());
    let make = Make::new(file.clone());
    Passed::all([
        Passed::equal(&stat.asked(at), &vec![Asked::Statted(file.clone())]),
        Passed::equal(&list.asked(at), &vec![Asked::Listed(Root::from(file.clone()))]),
        Passed::equal(&make.asked(at), &vec![Asked::Made(file.clone())]),
        Passed::equal(&write.asked(at), &vec![Asked::Wrote(file.clone(), text.clone())]),
        Passed::equal(&append.asked(at), &vec![Asked::Appended(file.clone(), text.clone())]),
        Passed::equal(&lock.asked(at), &vec![Asked::Locked(file.clone())]),
        Passed::equal(&lock.unlock().asked(at), &vec![Asked::Unlocked(file.clone())]),
        Passed::equal(&read.asked(at), &vec![Asked::Read(file.clone())]),
        Passed::equal(&read.heard(&answers.read, at), &Ok(text)),
        Passed::equal(&read.heard(&answers.missing, at), &Err(Refusal::Missing)),
        Passed::equal(&from.asked(at), &vec![Asked::ReadFrom(file.clone(), Size::new(2))]),
        Passed::equal(&from.heard(&answers.read, at), &Ok(Bytes::new(b"said plainly".to_vec()))),
        Passed::equal(&stat.heard(&answers.kinded, at), &Kind::Directory),
        Passed::equal(&stat.heard(&answers.missing, at), &Kind::Missing),
        Passed::equal(
            &list.heard(&answers.listed, at),
            &Ok(vec![Location::from("/w/a.txt"), Location::from("/w/b.txt")]),
        ),
        Passed::equal(&list.heard(&answers.missing, at), &Err(Refusal::Missing)),
        Passed::equal(&make.heard(&answers.written, at), &Ok(Written)),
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
    let file = Location::from("/w/a.txt");
    let read: FileOf<Timeout> = FileOf::from(&argument);
    let written: FileOf<u32> = FileOf::from(file.clone());
    Passed::all([
        Passed::equal(&read.clone().asked(at), &vec![Asked::Read(file.clone())]),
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
    let file = Location::from("/w/a.log");
    let tail = Tail::new(file.clone(), Size::new(8), Timeout::new(3));
    let tailed = tail.heard(&answers.tailed, at)?;
    Passed::all([
        Passed::equal(&tail.asked(at), &vec![Asked::Tailed(file, Size::new(8), Timeout::new(3))]),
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
        Spawn::new(Program::new("cargo".to_owned()), words, Location::from("/w"))
    };
    let failing = Ran::Failed(Printed::default(), Complained::default());
    let mixed = [Answered::Ran(Elapsed::default(), vec![Ok(failing), Err(Refusal::Missing), Ok(Ran::Overdue)])];
    let spawned = spawn("test").heard(&answers.after, at)?;
    let spent = |start| spawned.spent(start).map(|took| Duration::from(took).as_secs());
    let fanned = Fanned::new(vec![spawn("one"), spawn("two"), spawn("three")]);
    let Some(Asked::Ran(calls)) = fanned.asked(at).into_iter().next() else {
        return Err("a fan asks for calls".into());
    };
    let commands: Vec<Command> = calls.iter().map(Call::command).collect();
    let words: Vec<Vec<&OsStr>> = commands.iter().map(|command| command.get_args().collect()).collect();
    let exits = fanned.heard(&mixed, at).into_iter().map(|each| each.map(|one| one.exit())).collect::<Vec<_>>();
    let named = |word: &'static str| vec![OsStr::new(word)];
    Passed::all([
        Passed::equal(&spawned.exit(), &Exit::Passed),
        Passed::equal(&spent(None), &Some(5)),
        Passed::equal(&spent(Some(at)), &Some(0)),
        Passed::equal(&spent(Some(at.after(Elapsed::from(Duration::from_secs(1))))), &None),
        Passed::equal(&words, &vec![named("one"), named("two"), named("three")]),
        Passed::equal(&exits, &vec![Ok(Exit::Failed), Err(Refusal::Missing), Ok(Exit::Failed)]),
        Passed::equal(&spawn("test").heard(&answers.written, at).map(|one| one.exit()), &Err(Refusal::Unrecorded)),
    ])
}

#[test]
fn asking_for_many_things_at_once_splits_the_answer_among_them() -> Result<ExitCode, Failed> {
    let answers = Answers::of()?;
    let at = Answers::at()?;
    let [one, two] = Answers::reads();
    let mut hearing = Hearing::new(&answers.gathered, at);
    let split = (hearing.heard(&None::<Read>), hearing.heard(&one), hearing.heard(&vec![two]));
    let reads = Vec::from(Answers::reads());
    let said = |text: &str| Ok(Text::new(text.to_owned()));
    Passed::all([
        Passed::equal(&reads.heard(&answers.gathered, at), &vec![said("first"), said("second")]),
        Passed::equal(&reads.heard(&answers.read, at), &vec![said("said plainly"), Err(Refusal::Unrecorded)]),
        Passed::equal(&reads.asked(at).len(), &2),
        Passed::equal(&split, &(None, said("first"), vec![said("second")])),
        Passed::equal(&Some(one.clone()).asked(at), &one.asked(at)),
        Passed::equal(&Some(one).heard(&answers.read, at), &Some(said("said plainly"))),
        Passed::equal(&None::<Read>.heard(&answers.read, at), &None),
        Passed::equal(&None::<Read>.asked(at), &Vec::new()),
    ])
}

#[test]
fn a_statement_is_captured_from_the_query_that_asks_it_and_replayed_into_its_rows() -> Result<ExitCode, Failed> {
    let answers = Answers::of()?;
    let at = Answers::at()?;
    let commit = Answers::written();
    let rows = vec![vec![Value::Text(TASK.to_owned())]];
    let Some(Asked::Committed(statements)) = commit.asked(at).into_iter().next() else {
        return Err("a commit asks the store to write its statements".into());
    };
    let [statement] = statements.clone().try_into().map_err(|_statements| "a batch asks for one statement")?;
    let fetch = Fetch::new(statement.clone());
    Passed::all([
        Passed::equal(&fetch.asked(at), &vec![Asked::Fetched(statement)]),
        Passed::equal(&Commit::from(statements.clone()), &commit),
        Passed::equal(&Commit::of(Commit::from(statements)), &commit),
        Passed::equal(&commit.counted(), &store_ports::Written::new(1)),
        Passed::equal(&fetch.heard(&[Answered::Rows(rows.clone())], at), &Ok(rows)),
        Passed::equal(&fetch.heard(&[Answered::Rows(Vec::new())], at), &Ok(Vec::new())),
        Passed::equal(&commit.heard(&answers.committed, at), &Ok(store_ports::Written::new(2))),
        Passed::equal(&Commit::from(Vec::new()).counted(), &store_ports::Written::default()),
    ])
}

#[test]
fn a_tape_plays_a_state_that_asks_for_nothing_without_spending_an_answer() -> Result<ExitCode, Failed> {
    let answers = Answers::of()?;
    let at = Answers::at()?;
    let held = [answers.read, answers.gathered];
    let recorder = Recorder::of(&held);
    let single = || Single(Read::new(Location::from("/w/a.txt")));
    let one = single().driven(Tape::new(at, &recorder));
    let nothing = Reading(Vec::new()).driven(Tape::new(at, &recorder));
    let two = Reading(Vec::from(Answers::reads())).driven(Tape::new(at, &recorder));
    let unanswered = single().driven(Tape::new(at, &recorder));
    let [first, second] = ["/w/a.txt", "/w/b.txt"].map(|path| Asked::Read(Location::from(path)));
    let said = |text: &str| Ok(Text::new(text.to_owned()));
    Passed::all([
        Passed::equal(&one, &Played::Out(said("said plainly"))),
        Passed::equal(&nothing, &Played::Out(Vec::new())),
        Passed::equal(&two, &Played::Out(vec![said("first"), said("second")])),
        Passed::equal(&unanswered, &Played::Short(Exhausted)),
        Passed::equal(&recorder.asked.into_inner(), &vec![first.clone(), first.clone(), second, first]),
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
