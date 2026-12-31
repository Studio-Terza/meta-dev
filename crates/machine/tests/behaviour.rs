use std::process::ExitCode;
use std::time::Duration;

use console_ports::{Process, Shown};
use dispatch_ports::{Call, Output, SystemShell};
use file_ports::{Bytes, Location, Root, Size, Text};
use machine::{
    Answered, Answerer, Append, Both, Commit, Crew, Driven, Ended, Exhausted, Exit, Fanned, Fetch, FileOf, List, Make,
    Played, Read, ReadFrom, Recordings, Refusal, Request, Say, Spawned, State, Statement, Tail, Tape, Unparsed,
    Unstored, Write, Written,
};
use newtype::{Count, Newtype};
use port_core::{Pass, Run, Serve};
use port_derive::Op;
use store_ports::{Argument, Batch, Execute, Fetches, Prepared, Query, Sql, StoreFailure, Value};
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

#[derive(Debug)]
struct Recorder;

#[derive(Clone, Copy, Debug, Op)]
struct Asking;

#[derive(Debug)]
struct Echoing;

#[derive(Debug)]
struct Single(Read);

#[derive(Debug)]
struct Reading(Vec<Read>);

#[derive(Debug)]
struct Resting(Pause);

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
    fn heard<R: Request>(request: &R, answers: &[Answered]) -> Result<R::Answer, Failed> {
        Ok(request.answer(&Recordings::new(answers.to_vec()), &mut Answers::at()?)?)
    }

    fn told<R: Request>(request: &R, answers: &[Answered]) -> Result<Shown, Failed> {
        let recordings = Recordings::new(answers.to_vec());
        let _answered = request.answer(&recordings, &mut Answers::at()?)?;
        Ok(recordings.told())
    }
}

impl Query for Asking {
    type Rows = Vec<Vec<Value>>;

    fn rows(self, statements: &mut impl Fetches) -> Result<Vec<Vec<Value>>, StoreFailure> {
        statements.fetched(Sql::new(READS), Vec::new())
    }
}

impl Batch for Asking {
    type Failure = StoreFailure;

    type Done = store_ports::Written;

    fn written(self, statements: &mut impl Execute) -> Result<store_ports::Written, StoreFailure> {
        Ok(store_ports::Written::new(Count::of(self.rows(statements)?)))
    }
}

impl Fetches for Echoing {
    fn fetched(&mut self, sql: Sql, _arguments: Vec<Argument>) -> Result<Vec<Vec<Value>>, StoreFailure> {
        Ok(vec![vec![Value::Text(format!("{sql:?}"))]])
    }
}

impl Serve<store_ports::Read<Statement>> for Echoing {
    fn served(
        &self,
        _pass: Pass<'_, store_ports::Read<Statement>>,
        read: store_ports::Read<Statement>,
    ) -> Result<Vec<Vec<Value>>, StoreFailure> {
        read.rows(&mut Echoing)
    }
}

impl Serve<store_ports::Write<Commit>> for Echoing {
    fn served(
        &self,
        _pass: Pass<'_, store_ports::Write<Commit>>,
        _write: store_ports::Write<Commit>,
    ) -> Result<store_ports::Written, StoreFailure> {
        Ok(store_ports::Written::default())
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
    let absent = Location::from("/w/a.txt");
    let run = Run::root();
    let (clock, shell) = (run.port(SystemClock), run.port(SystemShell));
    let (console, store) = (run.port(Process), run.port(Unstored));
    let crew = Crew::new(&clock, &shell, &console, &file_ports::Absent, &store);
    let echoing = run.port(Echoing);
    let stored = Crew::new(&clock, &shell, &console, &file_ports::Absent, &echoing);
    let echoed = vec![vec![Value::Text(format!("{:?}", Sql::new(READS)))]];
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
        Passed::equal(&Fetch::new(Asking).answer(&stored, &mut at.clone())?, &Ok(echoed)),
        Passed::equal(&Fetch::new(Asking).answer(&crew, &mut at.clone())?, &Err(unopened())),
        Passed::equal(&Answers::written().answer(&crew, &mut at.clone())?, &Err(unopened())),
    ])
}

#[test]
fn a_recorded_refusal_says_why_and_an_answer_to_something_else_is_no_answer() -> Result<ExitCode, Failed> {
    let refused = Answers::of()?.refused;
    let [read, _other] = Answers::reads();
    let reads: Vec<Read> = refused.iter().map(|_answer| read.clone()).collect();
    let torn = || Err(Refusal::said("torn"));
    Passed::equal(&Recorder::heard(&reads, &refused)?, &vec![torn(), torn(), torn(), Err(Refusal::Unrecorded)])
}

#[test]
fn a_tape_s_clock_moves_on_by_the_time_each_answer_took() -> Result<ExitCode, Failed> {
    let answers = Answers::of()?;
    let at = Answers::at()?;
    let recordings = Recordings::new(answers.paused.clone());
    let rested = Resting(Pause::new(3)).driven(Tape::new(at, &recordings));
    let line = Say::new(Shown::said("a line"));
    Passed::all([
        Passed::equal(&rested, &Played::Out(at.after(Elapsed::from(Duration::from_secs(3))))),
        Passed::equal(&Recorder::told(&Pause::new(3), &answers.paused)?, &Shown::said("pause 3\n")),
        Passed::equal(&Recorder::told(&line, &answers.said)?, &Shown::said("say a line\n")),
    ])
}

#[test]
fn every_file_request_asks_for_its_path_and_hears_what_the_answer_filed() -> Result<ExitCode, Failed> {
    let answers = Answers::of()?;
    let file = Location::from("/w/a.txt");
    let text = Text::new("said plainly".to_owned());
    let read = Read::new(file.clone());
    let from = ReadFrom::new(file.clone(), Size::new(2));
    let list = List::new(Root::from(file.clone()));
    let write = Write::new(file.clone(), text.clone());
    let append = Append::new(file.clone(), text.clone());
    let make = Make::new(file);
    let told = |line: &str| Shown::said(format_args!("{line}\n"));
    Passed::all([
        Passed::equal(&Recorder::told(&list, &answers.listed)?, &told("list /w/a.txt")),
        Passed::equal(&Recorder::told(&make, &answers.written)?, &told("make /w/a.txt")),
        Passed::equal(&Recorder::told(&write, &answers.written)?, &told("write /w/a.txt:\nsaid plainly")),
        Passed::equal(&Recorder::told(&append, &answers.written)?, &told("append /w/a.txt:\nsaid plainly")),
        Passed::equal(&Recorder::told(&read, &answers.read)?, &told("read /w/a.txt")),
        Passed::equal(&Recorder::heard(&read, &answers.read)?, &Ok(text)),
        Passed::equal(&Recorder::heard(&read, &answers.missing)?, &Err(Refusal::Missing)),
        Passed::equal(&Recorder::told(&from, &answers.read)?, &told("read /w/a.txt from 2")),
        Passed::equal(&Recorder::heard(&from, &answers.read)?, &Ok(Bytes::new(b"said plainly".to_vec()))),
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
        Passed::equal(&Recorder::told(&read.clone(), &answers.spanned)?, &Shown::said("read /w/a.txt\n")),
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
    let tail = Tail::new(file, Size::new(8), Timeout::new(3));
    let tailed = Recorder::heard(&tail, &answers.tailed)??;
    Passed::all([
        Passed::equal(&Recorder::told(&tail, &answers.tailed)?, &Shown::said("tail /w/a.log last 8 within 3\n")),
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
        let call = Call::new("cargo", vec![named.to_owned()], Location::from("/w"), Timeout::new(9));
        call.printing(Output::Inherited)
    };
    let spawned = Recorder::heard(&spawn("test"), &answers.after)??;
    let lasting = |seconds| Elapsed::from(Duration::from_secs(seconds));
    let later = |seconds| Some(at.after(lasting(seconds)));
    let fanned = Fanned::new(vec![spawn("one"), spawn("two"), spawn("three")]);
    let ran = "run 3 at once\n+9 cargo one in /w\n+9 cargo two in /w\n+9 cargo three in /w\n";
    let heard = Recorder::heard(&fanned, &answers.mixed)?;
    let exits = heard.into_iter().map(|each| each.map(|one| one.exit())).collect::<Vec<_>>();
    let unrecorded = Recorder::heard(&spawn("test"), &answers.written)?;
    Passed::all([
        Passed::equal(&spawned.exit(), &Exit::Passed),
        Passed::equal(&spawned.spent(None), &Some(lasting(5))),
        Passed::equal(&spawned.spent(later(5)), &Some(lasting(0))),
        Passed::equal(&spawned.spent(later(6)), &None),
        Passed::equal(&Recorder::told(&fanned, &answers.mixed)?, &Shown::said(ran)),
        Passed::equal(&exits, &vec![Ok(Exit::Failed), Err(Refusal::Missing), Ok(Exit::Failed)]),
        Passed::equal(&unrecorded.map(|one| one.exit()), &Err(Refusal::Unrecorded)),
    ])
}

#[test]
fn both_runs_its_two_calls_at_once_and_hears_each_and_the_second_may_be_left_out() -> Result<ExitCode, Failed> {
    let answers = Answers::of()?;
    let call = |named: &str| Call::new("cargo", vec![named.to_owned()], Location::from("/w"), Timeout::new(9));
    let asked = |both: &Both<Call, Call>| Recorder::told(both, &answers.mixed);
    let heard = |both: &Both<Call, Call>| -> Result<String, Failed> {
        Ok(Recorder::heard(both, &answers.mixed)?.heard(|first, second| {
            let exit = |one: Result<Spawned, Refusal>| one.map(|spawned| spawned.exit());
            format!("{:?} {:?}", exit(first), second.map(exit))
        }))
    };
    let two = Both::new(call("one"), Some(call("two")));
    let one = Both::new(call("one"), None);
    Passed::all([
        Passed::equal(
            &[asked(&two)?, asked(&one)?],
            &[
                Shown::said("run 2 at once\n+9 cargo one in /w\n+9 cargo two in /w\n"),
                Shown::said("run 1 at once\n+9 cargo one in /w\n"),
            ],
        ),
        Passed::equal(&heard(&two)?, &String::from("Ok(Failed) Some(Err(Missing))")),
        Passed::equal(&heard(&one)?, &String::from("Ok(Failed) None")),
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
        Passed::equal(&Recorder::told(&reads, &answers.gathered)?, &Shown::said("read /w/a.txt\nread /w/b.txt\n")),
        Passed::equal(&Recorder::told(&Some(one.clone()), &answers.read)?, &Shown::said("read /w/a.txt\n")),
        Passed::equal(&Recorder::heard(&Some(one), &answers.read)?, &Some(said("said plainly"))),
        Passed::equal(&Recorder::heard(&None::<Read>, &[])?, &None),
        Passed::equal(&Recorder::told(&None::<Read>, &[])?, &Shown::default()),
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
        Passed::equal(&Recorder::told(&fetch, &answers.rows)?, &Shown::said(fetched)),
        Passed::equal(&Recorder::told(&commit, &answers.committed)?, &Shown::said(committed)),
        Passed::equal(&Commit::of(commit.clone()), &commit),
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
    let recorder = Recordings::new([answers.read, answers.gathered].concat());
    let single = || Single(Read::new(Location::from("/w/a.txt")));
    let one = single().driven(Tape::new(at, &recorder));
    let nothing = Reading(Vec::new()).driven(Tape::new(at, &recorder));
    let two = Reading(Vec::from(Answers::reads())).driven(Tape::new(at, &recorder));
    let unanswered = single().driven(Tape::new(at, &recorder));
    let asked = "read /w/a.txt\nread /w/a.txt\nread /w/b.txt\nread /w/a.txt\n";
    let said = |text: &str| Ok(Text::new(text.to_owned()));
    Passed::all([
        Passed::equal(&one, &Played::Out(said("said plainly"))),
        Passed::equal(&nothing, &Played::Out(Vec::new())),
        Passed::equal(&two, &Played::Out(vec![said("first"), said("second")])),
        Passed::equal(&unanswered, &Played::Short(Exhausted)),
        Passed::equal(&recorder.told(), &Shown::said(asked)),
    ])
}
