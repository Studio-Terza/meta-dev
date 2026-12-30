use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::process::{Command, ExitCode};
use std::time::Duration;

use console_ports::{Process, Shown};
use dispatch_ports::{Call, Output, Ran, SystemShell};
use file_ports::{Bytes, Disk, Kind, Location, Root, Size, Text};
use machine::{
    Absent, Answered, Answerer, Append, Commit, Crew, Driven, Edge, Ended, Exhausted, Exit, Fanned, Fetch, FileOf,
    Keyed, List, Lock, Make, Played, Read, ReadFrom, Recordings, Refusal, Request, Say, Stat, State, Statement, Tail,
    Tailed, Tape, Unlock, Unparsed, Unstored, Write, Written,
};
use newtype::{Count, Newtype};
use newtype_derive::Newtype;
use pipeline::Measure;
use port_core::Run;
use port_derive::Op;
use store_ports::{Argument, Batch, Execute, Prepared, Sql, StoreFailure, Value};
use test_failure::{Failed, Passed};
use timer_ports::{Due, Elapsed, Pause, SystemClock, Timeout, Wall};

const START: &str = "2026-12-02T00:00:00Z";
const TASK: &str = "worker";
const READS: &str = "SELECT task FROM overruns";
const WRITES: &str = "INSERT OR IGNORE INTO overruns (task) VALUES (?1)";

#[derive(json_derive::Foreign, Debug, serde::Deserialize)]
struct Answers {
    read: Vec<Answered>,
    missing: Vec<Answered>,
    refused: Vec<Answered>,
    tailed: Vec<Answered>,
    listed: Vec<Answered>,
    kinded: Vec<Answered>,
    kinds: Vec<Answered>,
    written: Vec<Answered>,
    after: Vec<Answered>,
    mixed: Vec<Answered>,
    paused: Vec<Answered>,
    said: Vec<Answered>,
    rows: Vec<Answered>,
    emptied: Vec<Answered>,
    committed: Vec<Answered>,
    gathered: Vec<Answered>,
    spanned: Vec<Answered>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Asked {
    Ran(Vec<Call>),
    Paused(Pause),
    Said(Shown),
    Read(Location),
    ReadFrom(Location, Size),
    Tailed(Location, Size, Timeout),
    Statted(Location),
    Listed(Location),
    Made(Location),
    Wrote(Location, Text),
    Appended(Location, Text),
    Locked(Location),
    Unlocked(Location),
    Fetched(Statement),
    Committed(Vec<Statement>),
}

#[derive(Debug)]
struct Recorder {
    answers: Recordings,
    asked: RefCell<Vec<Asked>>,
}

#[derive(Debug, Op)]
struct Asking;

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
        Ok(START.parse()?)
    }

    fn written() -> Commit {
        Commit::of(Prepared::written(WRITES, [Ok(Argument::Text(String::from(TASK)))]))
    }

    fn reads() -> [Read; 2] {
        ["/w/a.txt", "/w/b.txt"].map(|path| Read::new(Location::from(path)))
    }
}

impl Recorder {
    fn of(answers: &[Answered]) -> Recorder {
        Recorder { answers: Recordings::new(answers.to_vec()), asked: RefCell::default() }
    }

    fn noted(&self, asked: Asked) {
        self.asked.borrow_mut().joining(vec![asked]);
    }

    fn heard<R: Request>(request: &R, answers: &[Answered]) -> Result<R::Answer, Failed> {
        Ok(request.answer(&Recordings::new(answers.to_vec()), &mut Answers::at()?)?)
    }

    fn asking<R: Request>(request: &R, answers: &[Answered]) -> Result<Vec<Asked>, Failed> {
        let recorder = Recorder::of(answers);
        let _answered = request.answer(&recorder, &mut Answers::at()?)?;
        Ok(recorder.asked.into_inner())
    }
}

impl Answerer for Recorder {
    fn ran(&self, calls: Vec<Call>, now: &mut Wall) -> Result<Vec<Result<Ran, Refusal>>, Exhausted> {
        self.noted(Asked::Ran(calls.clone()));
        self.answers.ran(calls, now)
    }

    fn paused(&self, pause: Pause, now: Wall) -> Result<Wall, Exhausted> {
        self.noted(Asked::Paused(pause));
        self.answers.paused(pause, now)
    }

    fn said(&self, line: &Shown, now: Wall) -> Result<Wall, Exhausted> {
        self.noted(Asked::Said(line.clone()));
        self.answers.said(line, now)
    }

    fn read(&self, file: &Location) -> Result<Result<Bytes, Refusal>, Exhausted> {
        self.noted(Asked::Read(file.clone()));
        self.answers.read(file)
    }

    fn read_from(&self, file: &Location, from: Size) -> Result<Result<Bytes, Refusal>, Exhausted> {
        self.noted(Asked::ReadFrom(file.clone(), from));
        self.answers.read_from(file, from)
    }

    fn tailed(&self, file: &Location, length: Size, bound: Timeout) -> Result<Result<Tailed, Refusal>, Exhausted> {
        self.noted(Asked::Tailed(file.clone(), length, bound));
        self.answers.tailed(file, length, bound)
    }

    fn kind(&self, file: &Location) -> Result<Kind, Exhausted> {
        self.noted(Asked::Statted(file.clone()));
        self.answers.kind(file)
    }

    fn listed(&self, directory: &Location) -> Result<Result<Vec<Location>, Refusal>, Exhausted> {
        self.noted(Asked::Listed(directory.clone()));
        self.answers.listed(directory)
    }

    fn made(&self, directory: &Location) -> Result<Result<Written, Refusal>, Exhausted> {
        self.noted(Asked::Made(directory.clone()));
        self.answers.made(directory)
    }

    fn wrote(&self, file: &Location, text: &Text) -> Result<Result<Written, Refusal>, Exhausted> {
        self.noted(Asked::Wrote(file.clone(), text.clone()));
        self.answers.wrote(file, text)
    }

    fn appended(&self, file: &Location, text: &Text) -> Result<Result<Written, Refusal>, Exhausted> {
        self.noted(Asked::Appended(file.clone(), text.clone()));
        self.answers.appended(file, text)
    }

    fn locked(&self, file: &Location) -> Result<Result<Written, Refusal>, Exhausted> {
        self.noted(Asked::Locked(file.clone()));
        self.answers.locked(file)
    }

    fn unlocked(&self, file: &Location) -> Result<Result<Written, Refusal>, Exhausted> {
        self.noted(Asked::Unlocked(file.clone()));
        self.answers.unlocked(file)
    }

    fn fetched(&self, statement: &Statement) -> Result<Result<Vec<Vec<Value>>, Refusal>, Exhausted> {
        self.noted(Asked::Fetched(statement.clone()));
        self.answers.fetched(statement)
    }

    fn committed(&self, statements: &[Statement]) -> Result<Result<store_ports::Written, Refusal>, Exhausted> {
        self.noted(Asked::Committed(statements.to_vec()));
        self.answers.committed(statements)
    }
}

impl Batch for Asking {
    type Failure = StoreFailure;

    type Done = store_ports::Written;

    fn written(self, statements: &mut impl Execute) -> Result<store_ports::Written, StoreFailure> {
        let rows = statements.fetched(Sql::new(READS), Vec::new())?;
        Ok(store_ports::Written::new(Count::of(rows)))
    }
}

impl Edge<Text> for Opened {
    type Next = Shut;

    fn take(self, _: Text) -> Shut {
        Shut { turns: Turns(self.turns.0.saturating_add(1)) }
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

    fn answer<A: Answerer>(&self, answers: &A, now: &mut Wall) -> Result<Self::Answer, Exhausted> {
        self.0.answer(answers, now)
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

    fn answer<A: Answerer>(&self, answers: &A, now: &mut Wall) -> Result<Self::Answer, Exhausted> {
        self.0.answer(answers, now)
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

    fn answer<A: Answerer>(&self, answers: &A, now: &mut Wall) -> Result<Wall, Exhausted> {
        self.0.answer(answers, now)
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
fn a_crew_hands_each_request_to_its_port_and_hears_what_the_port_said() -> Result<ExitCode, Failed> {
    let at = Answers::at()?;
    let commit = Answers::written();
    let Some(Asked::Committed(statements)) = Recorder::asking(&commit, &Answers::of()?.committed)?.into_iter().next()
    else {
        return Err("a commit asks the store to write its statements".into());
    };
    let [statement] = statements.try_into().map_err(|_statements| "a batch asks for one statement")?;
    let absent = Location::from("/w/a.txt");
    let run = Run::root();
    let (clock, shell) = (run.port(SystemClock), run.port(SystemShell));
    let (console, store) = (run.port(Process), run.port(Unstored));
    let crew = Crew::new(&clock, &shell, &console, &file_ports::Absent, &store);
    let here = Location::from(env!("CARGO_MANIFEST_DIR"));
    let spawn = Call::new("true", Vec::new(), here, Timeout::LONGEST).printing(Output::Inherited);
    let spawned = spawn.answer(&crew, &mut at.clone())?;
    let unopened = || Refusal::said("cannot open the store: no store is open for this run");
    Passed::all([
        Passed::equal(&spawned.map(|one| one.exit()), &Ok(Exit::Passed)),
        Passed::equal(
            &ReadFrom::new(absent.clone(), Size::new(0)).answer(&crew, &mut at.clone())?,
            &Err(Refusal::Missing),
        ),
        Passed::equal(&List::new(Root::from(absent)).answer(&crew, &mut at.clone())?, &Err(Refusal::Missing)),
        Passed::equal(&Fetch::new(statement).answer(&crew, &mut at.clone())?, &Err(unopened())),
        Passed::equal(&commit.answer(&crew, &mut at.clone())?, &Err(unopened())),
    ])
}

#[test]
fn a_crew_unlocks_only_the_file_it_is_asked_to() -> Result<ExitCode, Failed> {
    let scratch = tempfile::tempdir()?;
    let [one, two] = ["one.lock", "two.lock"].map(|name| Lock::new(Location::from(scratch.path()).join(name)));
    let run = Run::root();
    let (clock, shell) = (run.port(SystemClock), run.port(SystemShell));
    let (console, store) = (run.port(Process), run.port(Unstored));
    let crew = Crew::new(&clock, &shell, &console, &Disk, &store);
    let mut at = Answers::at()?;
    let locked = [one.answer(&crew, &mut at)?, two.answer(&crew, &mut at)?];
    let unlocked = one.unlock().answer(&crew, &mut at)?;
    let again = [one.answer(&crew, &mut at)?, two.answer(&crew, &mut at)?];
    Passed::all([
        Passed::equal(&locked, &[Ok(Written), Ok(Written)]),
        Passed::equal(&unlocked, &Ok(Written)),
        Passed::equal(&again, &[Ok(Written), Err(Refusal::Taken)]),
    ])
}

#[test]
fn a_recorded_refusal_says_why_and_an_answer_to_something_else_is_no_answer() -> Result<ExitCode, Failed> {
    let refused = Answers::of()?.refused;
    let [read, _other] = Answers::reads();
    let reads: Vec<Read> = refused.iter().map(|_answer| read.clone()).collect();
    let torn = || Err(Refusal::said("torn"));
    Passed::equal(
        &Recorder::heard(&reads, &refused)?,
        &vec![torn(), torn(), torn(), Err(Refusal::Taken), Err(Refusal::Unrecorded)],
    )
}

#[test]
fn a_tape_s_clock_moves_on_by_the_time_each_answer_took() -> Result<ExitCode, Failed> {
    let answers = Answers::of()?;
    let at = Answers::at()?;
    let recorder = Recorder::of(&answers.paused);
    let rested = Resting(Pause::new(3)).driven(Tape::new(at, &recorder));
    let line = Say::new(Shown::said("a line"));
    Passed::all([
        Passed::equal(&rested, &Played::Out(at.after(Elapsed::from(Duration::from_secs(3))))),
        Passed::equal(&recorder.asked.into_inner(), &vec![Asked::Paused(Pause::new(3))]),
        Passed::equal(&Recorder::asking(&line, &answers.said)?, &vec![Asked::Said(Shown::said("a line"))]),
    ])
}

#[test]
fn a_run_with_no_store_open_refuses_every_fetch_and_commit_with_why() -> Result<ExitCode, Failed> {
    let written = Answers::written();
    let asked = Recorder::asking(&written, &Answers::of()?.committed)?;
    let Some(Asked::Committed(statements)) = asked.into_iter().next() else {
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
        Passed::equal(&committed, &Err(unopened)),
        Passed::equal(asking.to_string().as_str(), "machine::statement::Commit 1, machine::statement::Statement 1"),
    ])
}

#[test]
fn every_file_request_asks_for_its_path_and_hears_what_the_answer_filed() -> Result<ExitCode, Failed> {
    let answers = Answers::of()?;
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
        Passed::equal(&Recorder::asking(&stat, &answers.kinded)?, &vec![Asked::Statted(file.clone())]),
        Passed::equal(&Recorder::asking(&list, &answers.listed)?, &vec![Asked::Listed(file.clone())]),
        Passed::equal(&Recorder::asking(&make, &answers.written)?, &vec![Asked::Made(file.clone())]),
        Passed::equal(&Recorder::asking(&write, &answers.written)?, &vec![Asked::Wrote(file.clone(), text.clone())]),
        Passed::equal(
            &Recorder::asking(&append, &answers.written)?,
            &vec![Asked::Appended(file.clone(), text.clone())],
        ),
        Passed::equal(&Recorder::asking(&lock, &answers.written)?, &vec![Asked::Locked(file.clone())]),
        Passed::equal(&Recorder::asking(&lock.unlock(), &answers.written)?, &vec![Asked::Unlocked(file.clone())]),
        Passed::equal(&Recorder::asking(&read, &answers.read)?, &vec![Asked::Read(file.clone())]),
        Passed::equal(&Recorder::heard(&read, &answers.read)?, &Ok(text)),
        Passed::equal(&Recorder::heard(&read, &answers.missing)?, &Err(Refusal::Missing)),
        Passed::equal(&Recorder::asking(&from, &answers.read)?, &vec![Asked::ReadFrom(file.clone(), Size::new(2))]),
        Passed::equal(&Recorder::heard(&from, &answers.read)?, &Ok(Bytes::new(b"said plainly".to_vec()))),
        Passed::equal(&Recorder::heard(&stat, &answers.kinded)?, &Kind::Directory),
        Passed::equal(&Recorder::heard(&stat, &answers.missing)?, &Kind::Missing),
        Passed::equal(
            &Recorder::heard(&vec![stat.clone(), stat.clone(), stat.clone(), stat], &answers.kinds)?,
            &vec![Kind::File, Kind::Directory, Kind::Link, Kind::Missing],
        ),
        Passed::equal(
            &Recorder::heard(&list, &answers.listed)?,
            &Ok(vec![Location::from("/w/a.txt"), Location::from("/w/b.txt")]),
        ),
        Passed::equal(&Recorder::heard(&list, &answers.missing)?, &Err(Refusal::Missing)),
        Passed::equal(&Recorder::heard(&make, &answers.written)?, &Ok(Written)),
        Passed::equal(&Recorder::heard(&write, &answers.written)?, &Ok(Written)),
        Passed::equal(&write.to_string(), &"/w/a.txt".to_owned()),
        Passed::equal(&Recorder::heard(&append, &answers.missing)?, &Err(Refusal::Missing)),
        Passed::equal(&append.to_string(), &"/w/a.txt".to_owned()),
        Passed::equal(&Recorder::heard(&lock, &answers.written)?, &Ok(Written)),
        Passed::equal(&lock.unlock(), &Unlock::new(file)),
        Passed::equal(&Recorder::heard(&lock.unlock(), &answers.missing)?, &Err(Refusal::Missing)),
    ])
}

#[test]
fn a_file_says_what_it_holds_or_why_not_and_takes_only_that() -> Result<ExitCode, Failed> {
    let answers = Answers::of()?;
    let argument = console_ports::Argument::new("/w/a.txt".into());
    let file = Location::from("/w/a.txt");
    let read: FileOf<Timeout> = FileOf::from(&argument);
    let written: FileOf<u32> = FileOf::from(file.clone());
    Passed::all([
        Passed::equal(&Recorder::asking(&read.clone(), &answers.spanned)?, &vec![Asked::Read(file.clone())]),
        Passed::equal(&Recorder::heard(&read, &answers.spanned)?, &Ok(Timeout::new(3))),
        Passed::equal(
            &Recorder::heard(&read, &answers.missing)?,
            &Err(Unparsed::Refused { file: file.clone(), said: Refusal::Missing }),
        ),
        Passed::equal(
            &Recorder::heard(&read, &answers.read)?,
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
    let file = Location::from("/w/a.log");
    let tail = Tail::new(file.clone(), Size::new(8), Timeout::new(3));
    let tailed = Recorder::heard(&tail, &answers.tailed)??;
    Passed::all([
        Passed::equal(
            &Recorder::asking(&tail, &answers.tailed)?,
            &vec![Asked::Tailed(file, Size::new(8), Timeout::new(3))],
        ),
        Passed::equal(&tailed.text(), &Ok(Text::new("the tail".to_owned()))),
        Passed::equal(&tailed.due(Timeout::new(61)), &Due::Pending),
        Passed::equal(&tailed.due(Timeout::new(60)), &Due::Passed),
        Passed::equal(&Recorder::heard(&tail, &answers.missing)?, &Err(Refusal::Missing)),
    ])
}

#[test]
fn a_spawn_hears_what_it_ran_how_long_it_took_and_when_it_ended() -> Result<ExitCode, Failed> {
    let answers = Answers::of()?;
    let at = Answers::at()?;
    let spawn = |named: &str| {
        let call = Call::new("cargo", vec![named.to_owned()], Location::from("/w"), Timeout::LONGEST);
        call.printing(Output::Inherited)
    };
    let spawned = Recorder::heard(&spawn("test"), &answers.after)??;
    let lasting = |seconds| Elapsed::from(Duration::from_secs(seconds));
    let later = |seconds| Some(at.after(lasting(seconds)));
    let fanned = Fanned::new(vec![spawn("one"), spawn("two"), spawn("three")]);
    let Some(Asked::Ran(calls)) = Recorder::asking(&fanned, &answers.mixed)?.into_iter().next() else {
        return Err("a fan asks for calls".into());
    };
    let commands: Vec<Command> = calls.iter().map(Call::command).collect();
    let words: Vec<Vec<&OsStr>> = commands.iter().map(|command| command.get_args().collect()).collect();
    let heard = Recorder::heard(&fanned, &answers.mixed)?;
    let exits = heard.into_iter().map(|each| each.map(|one| one.exit())).collect::<Vec<_>>();
    let unrecorded = Recorder::heard(&spawn("test"), &answers.written)?;
    let named = |word: &'static str| vec![OsStr::new(word)];
    Passed::all([
        Passed::equal(&spawned.exit(), &Exit::Passed),
        Passed::equal(&spawned.spent(None), &Some(lasting(5))),
        Passed::equal(&spawned.spent(later(5)), &Some(lasting(0))),
        Passed::equal(&spawned.spent(later(6)), &None),
        Passed::equal(&words, &vec![named("one"), named("two"), named("three")]),
        Passed::equal(&exits, &vec![Ok(Exit::Failed), Err(Refusal::Missing), Ok(Exit::Failed)]),
        Passed::equal(&unrecorded.map(|one| one.exit()), &Err(Refusal::Unrecorded)),
    ])
}

#[test]
fn asking_for_many_things_at_once_answers_each_in_its_turn() -> Result<ExitCode, Failed> {
    let answers = Answers::of()?;
    let mut at = Answers::at()?;
    let [one, _two] = Answers::reads();
    let reads = Vec::from(Answers::reads());
    let short = reads.answer(&Recordings::new(answers.read.clone()), &mut at);
    let said = |text: &str| Ok(Text::new(text.to_owned()));
    Passed::all([
        Passed::equal(&Recorder::heard(&reads, &answers.gathered)?, &vec![said("first"), said("second")]),
        Passed::equal(&short, &Err(Exhausted)),
        Passed::equal(&Recorder::asking(&reads, &answers.gathered)?.len(), &2),
        Passed::equal(&Recorder::asking(&Some(one.clone()), &answers.read)?, &Recorder::asking(&one, &answers.read)?),
        Passed::equal(&Recorder::heard(&Some(one), &answers.read)?, &Some(said("said plainly"))),
        Passed::equal(&Recorder::heard(&None::<Read>, &[])?, &None),
        Passed::equal(&Recorder::asking(&None::<Read>, &[])?, &Vec::new()),
    ])
}

#[test]
fn a_statement_is_captured_from_the_query_that_asks_it_and_replayed_into_its_rows() -> Result<ExitCode, Failed> {
    let answers = Answers::of()?;
    let commit = Answers::written();
    let rows = vec![vec![Value::Text(TASK.to_owned())]];
    let Some(Asked::Committed(statements)) = Recorder::asking(&commit, &answers.committed)?.into_iter().next() else {
        return Err("a commit asks the store to write its statements".into());
    };
    let [statement] = statements.clone().try_into().map_err(|_statements| "a batch asks for one statement")?;
    let fetch = Fetch::new(statement.clone());
    Passed::all([
        Passed::equal(&Recorder::asking(&fetch, &answers.rows)?, &vec![Asked::Fetched(statement)]),
        Passed::equal(&Commit::from(statements.clone()), &commit),
        Passed::equal(&Commit::of(Commit::from(statements)), &commit),
        Passed::equal(&commit.counted(), &store_ports::Written::new(Count::ONE)),
        Passed::equal(&Commit::of(Asking).counted(), &store_ports::Written::new(Count::ONE)),
        Passed::equal(&Recorder::heard(&fetch, &answers.rows)?, &Ok(rows)),
        Passed::equal(&Recorder::heard(&fetch, &answers.emptied)?, &Ok(Vec::new())),
        Passed::equal(&Recorder::heard(&fetch, &answers.missing)?, &Err(Refusal::Missing)),
        Passed::equal(&fetch.answer(&Recordings::new(Vec::new()), &mut Answers::at()?), &Err(Exhausted)),
        Passed::equal(&Recorder::heard(&commit, &answers.committed)?, &Ok(store_ports::Written::changed(2)?)),
        Passed::equal(&Commit::from(Vec::new()).counted(), &store_ports::Written::default()),
    ])
}

#[test]
fn a_tape_plays_a_state_that_asks_for_nothing_without_spending_an_answer() -> Result<ExitCode, Failed> {
    let answers = Answers::of()?;
    let at = Answers::at()?;
    let recorder = Recorder::of(&[answers.read, answers.gathered].concat());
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
    let said = || Text::new("said".to_owned());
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
