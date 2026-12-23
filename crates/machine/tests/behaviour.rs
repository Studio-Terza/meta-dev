use std::collections::BTreeMap;

use dispatch_ports::Ran;
use failure_derive::Embedded;
use file_ports::{Bytes, Kind, Location, Size, Text};
use machine::{
    Absent, Aged, Answered, Append, Asked, Both, Commit, Driven, Edge, Ended, Fanned, Fetch, File, Keyed, List, Lock,
    Make, Read, ReadFrom, Refusal, Request, Spawn, Stat, State, Statement, Tail, Tape, Unlock, Unstored, Write,
    Written,
};
use newtype_derive::Newtype;
use number_ports::{Count, Ordinal};
use port_core::Serve;
use store_derive::Statement;
use store_ports::{Read as Fetching, Statement as Spelled, Value, Write as Writing, Written as Stored};
use test_failure::{Embedded, Failed, Passed};
use timer_ports::{Elapsed, Timeout, Wall};

#[derive(Embedded)]
#[embedded("answers.toml")]
struct Goldens;

#[derive(strum::Display, Clone, Copy, Debug)]
enum Kept {
    #[strum(to_string = "answers.toml")]
    Answers,
}

#[derive(Debug, serde::Deserialize)]
struct Answers {
    start: Text,
    task: Text,
    unopened: Text,
    file: Location,
    other: Location,
    folder: Location,
    text: Text,
    first: Text,
    second: Text,
    size: Size,
    timeout: Timeout,
    tail: Text,
    born: Elapsed,
    touched: Elapsed,
    program: Text,
    words: Vec<Text>,
    took: Elapsed,
    stored: Count,
    answered: Recorded,
}

#[derive(Debug, serde::Deserialize)]
struct Recorded {
    read: Answered,
    missing: Answered,
    tailed: Answered,
    listed: Answered,
    kinded: Answered,
    written: Answered,
    after: Answered,
    committed: Answered,
    gathered: Answered,
}

#[derive(Statement, Debug)]
#[statement(
    r#"
INSERT
  OR IGNORE INTO overruns (task)
VALUES
  (?1)
"#
)]
struct Overrun {
    task: Named,
}

#[derive(Debug)]
struct Reading(File);

#[derive(Debug)]
struct Readings(Vec<File>);

#[derive(Newtype, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Named(Text);

#[derive(Debug, Default)]
struct Opening {
    held: BTreeMap<Named, Opened>,
    shut: BTreeMap<Named, Shut>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Opened {
    turns: Ordinal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Shut {
    turns: Ordinal,
}

impl Answers {
    fn of() -> Result<Answers, Failed> {
        Goldens::tree().cases(&Location::from(&Text::told(&Kept::Answers)))
    }

    fn at(&self) -> Result<Wall, Failed> {
        Ok(self.start.as_ref().parse()?)
    }

    fn overrun(&self) -> Commit {
        Commit::of(Overrun { task: Named::new(self.task.clone()) }.prepared())
    }

    fn named(&self) -> File {
        File::new(self.file.clone())
    }

    fn files(&self) -> Vec<File> {
        [&self.file, &self.other].map(|path| File::new(path.clone())).to_vec()
    }

    fn spawned(&self) -> Vec<Spawn> {
        let spawn = |said: &Text| Spawn {
            program: self.program.clone(),
            arguments: vec![said.clone()],
            directory: File::new(self.folder.clone()),
        };
        [&self.first, &self.second].map(spawn).to_vec()
    }

    fn told(&self) -> Vec<Result<Text, Refusal>> {
        [&self.first, &self.second].map(|text| Ok(text.clone())).to_vec()
    }
}

impl Edge<Text> for Opened {
    type Next = Shut;

    fn take(self, _: Text) -> Shut {
        Shut { turns: self.turns.next() }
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

impl State for Reading {
    type Asks = Read;
    type Next = Ended<Result<Text, Refusal>>;

    fn asks(&self) -> Read {
        Read(self.0.clone())
    }

    fn next(self, answer: Result<Text, Refusal>) -> Ended<Result<Text, Refusal>> {
        Ended(answer)
    }
}

impl State for Readings {
    type Asks = Vec<Read>;
    type Next = Ended<Vec<Result<Text, Refusal>>>;

    fn asks(&self) -> Vec<Read> {
        self.0.iter().cloned().map(Read).collect()
    }

    fn next(self, answer: Vec<Result<Text, Refusal>>) -> Ended<Vec<Result<Text, Refusal>>> {
        Ended(answer)
    }
}

#[test]
fn a_run_with_no_store_open_refuses_every_fetch_and_commit_with_why() -> Result<Passed, Failed> {
    let answers = Answers::of()?;
    let written = answers.overrun();
    let [statement] = written.statements() else { return Passed::found::<Statement>(None) };
    let fetched = Unstored.ask(Fetching(statement.clone())).map_err(|unread| Text::told(&unread));
    let committed = Unstored.ask(Writing(written)).map_err(|unwritten| Text::told(&unwritten));
    Passed::all([
        Passed::equal(&fetched, &Err(answers.unopened.clone())),
        Passed::equal(&committed, &Err(answers.unopened)),
    ])
}

#[test]
fn every_file_request_asks_for_its_path_and_hears_what_the_answer_filed() -> Result<Passed, Failed> {
    let answers = Answers::of()?;
    let at = answers.at()?;
    let file = answers.named();
    let Answers { text, size, answered, .. } = &answers;
    let from = ReadFrom(file.clone(), *size);
    Passed::all([
        Passed::equal(&Read(file.clone()).asked(at), &Asked::Read(file.clone())),
        Passed::equal(&Read(file.clone()).heard(&answered.read, at), &Ok(text.clone())),
        Passed::equal(&Read(file.clone()).heard(&answered.missing, at), &Err(Refusal::Missing)),
        Passed::equal(&from.asked(at), &Asked::ReadFrom(file.clone(), *size)),
        Passed::equal(&from.heard(&answered.read, at), &Ok(Bytes::from(text))),
        Passed::equal(&Stat(file.clone()).heard(&answered.kinded, at), &Kind::Directory),
        Passed::equal(&Stat(file.clone()).heard(&answered.missing, at), &Kind::Missing),
        Passed::equal(&List(file.clone()).heard(&answered.listed, at), &Ok(answers.files())),
        Passed::equal(&List(file.clone()).heard(&answered.missing, at), &Err(Refusal::Missing)),
        Passed::equal(&Make(file.clone()).heard(&answered.written, at), &Ok(Written)),
        Passed::equal(&Write(file.clone(), text.clone()).heard(&answered.written, at), &Ok(Written)),
        Passed::equal(&Append(file.clone(), text.clone()).heard(&answered.missing, at), &Err(Refusal::Missing)),
        Passed::equal(&Lock(file.clone()).heard(&answered.written, at), &Ok(Written)),
        Passed::equal(&Unlock(file).heard(&answered.missing, at), &Err(Refusal::Missing)),
    ])
}

#[test]
fn a_tail_hears_the_bytes_it_read_and_how_long_ago_the_file_was_born_and_touched() -> Result<Passed, Failed> {
    let answers = Answers::of()?;
    let at = answers.at()?;
    let Answers { size, timeout, born, touched, answered, .. } = &answers;
    let tail = Tail(answers.named(), *size, *timeout);
    let tailed = tail.heard(&answered.tailed, at);
    Passed::all([
        Passed::equal(&tail.asked(at), &Asked::Tailed(answers.named(), *size, *timeout)),
        Passed::equal(&tailed.as_ref().map(|read| read.bytes.clone()), &Ok(Bytes::from(&answers.tail))),
        Passed::equal(&tailed.as_ref().map(|read| read.aged), &Ok(Aged { born: *born, touched: *touched })),
        Passed::equal(&tail.heard(&answered.missing, at), &Err(Refusal::Missing)),
    ])
}

#[test]
fn a_spawn_hears_what_it_ran_how_long_it_took_and_when_it_ended() -> Result<Passed, Failed> {
    let answers = Answers::of()?;
    let at = answers.at()?;
    let Answers { first, second, answered, .. } = &answers;
    let printing = [first, second].map(|said| Ok(Ran::Succeeded(said.clone())));
    let ran = Answered::Ran(Elapsed::default(), printing.to_vec());
    let spawned = answers.spawned();
    let [spawn, _other] = spawned.as_slice() else { return Passed::found::<Spawn>(None) };
    let after = spawn.heard(&answered.after, at);
    let fanned = Fanned(spawned.clone());
    let words: Vec<Text> = match fanned.asked(at) {
        Asked::Ran(calls) => calls.iter().map(|call| Text::told(&call.shown(Location::clone))).collect(),
        _unspoken => Vec::new(),
    };
    let printed: Vec<Result<Ran, Refusal>> = fanned.heard(&ran, at).into_iter().map(|each| each.ran).collect();
    Passed::all([
        Passed::equal(&after.ran, &Ok(Ran::Succeeded(Text::default()))),
        Passed::equal(&after.took, &answers.took),
        Passed::equal(&after.ended, &at),
        Passed::equal(&words, &answers.words),
        Passed::equal(printed.as_slice(), printing.as_slice()),
        Passed::equal(&ran.ran(), &Some(&Ran::Succeeded(first.clone()))),
        Passed::equal(&answered.written.ran(), &None),
        Passed::equal(&spawn.heard(&answered.written, at).took, &Elapsed::default()),
    ])
}

#[test]
fn asking_for_many_things_at_once_splits_the_answer_among_them() -> Result<Passed, Failed> {
    let answers = Answers::of()?;
    let at = answers.at()?;
    let Answers { text, answered, .. } = &answers;
    let reads: Vec<Read> = answers.files().into_iter().map(Read).collect();
    let [first, second] = reads.as_slice() else { return Passed::found::<Read>(None) };
    let Both(one, two) = Both(first.clone(), second.clone()).heard(&answered.gathered, at);
    let asked = reads.asked(at);
    let leaves: Vec<Asked> = asked.leaves().collect();
    Passed::all([
        Passed::equal(&reads.heard(&answered.gathered, at), &answers.told()),
        Passed::equal(&leaves, &vec![first.asked(at), second.asked(at)]),
        Passed::equal(&vec![one, two], &answers.told()),
        Passed::equal(&Some(first.clone()).heard(&answered.read, at), &Some(Ok(text.clone()))),
        Passed::equal(&None::<Read>.heard(&answered.read, at), &None),
        Passed::equal(&None::<Read>.asked(at), &Asked::All(Vec::new())),
        Passed::equal(&Vec::<Read>::new().heard(&answered.gathered, at), &Vec::new()),
    ])
}

#[test]
fn a_statement_is_captured_from_the_query_that_asks_it_and_replayed_into_its_rows() -> Result<Passed, Failed> {
    let answers = Answers::of()?;
    let at = answers.at()?;
    let commit = answers.overrun();
    let rows = vec![vec![Value::Text(answers.task.clone())]];
    let [statement] = commit.statements() else { return Passed::found::<Statement>(None) };
    let fetch = Fetch(statement.clone());
    let again = Commit::of(Commit::from(commit.statements().to_vec()));
    Passed::all([
        Passed::equal(&commit.asked(at), &Asked::Committed(vec![statement.clone()])),
        Passed::equal(&fetch.asked(at), &Asked::Fetched(statement.clone())),
        Passed::equal(&again, &commit),
        Passed::equal(&fetch.heard(&Answered::Rows(Ok(rows.clone())), at), &Ok(rows)),
        Passed::equal(&fetch.heard(&Answered::Rows(Ok(Vec::new())), at), &Ok(Vec::new())),
        Passed::equal(&commit.heard(&answers.answered.committed, at), &Ok(Stored::new(answers.stored))),
        Passed::equal(Commit::from(Vec::new()).statements(), &[]),
    ])
}

#[test]
fn a_tape_plays_a_state_that_asks_for_nothing_without_spending_an_answer() -> Result<Passed, Failed> {
    let answers = Answers::of()?;
    let at = answers.at()?;
    let recorded = [&answers.answered.read, &answers.answered.gathered].map(Answered::clone);
    let [_read, gathered @ ..] = &recorded;
    let idle = Reading(answers.named()).driven(Tape::new(at, recorded.as_slice()));
    let nothing = Readings(Vec::new()).driven(Tape::new(at, recorded.as_slice()));
    let two = Readings(answers.files()).driven(Tape::new(at, gathered.as_slice()));
    Passed::all([
        Passed::equal(&idle.ended, &Some(Ok(answers.text.clone()))),
        Passed::equal(&idle.asked, &vec![Reading(answers.named()).asks().asked(at)]),
        Passed::equal(&nothing.ended, &Some(Vec::new())),
        Passed::equal(&nothing.asked, &Vec::new()),
        Passed::equal(&two.ended, &Some(answers.told())),
        Passed::equal(&two.asked, &vec![Readings(answers.files()).asks().asked(at)]),
        Passed::equal(&Readings(Vec::new()).driven(Tape::new(at, [].as_slice())).asked, &Vec::new()),
        Passed::equal(&Tape::new(at, recorded.as_slice()).made(|now| now), &at),
    ])
}

#[test]
fn a_keyed_collection_steps_the_state_it_holds_under_a_key_and_holds_nothing_absently() -> Result<Passed, Failed> {
    let Answers { task, text, .. } = Answers::of()?;
    let key = Named::new(task);
    let mut opening = Opening::default();
    let unheld = <Opening as Keyed<Opened, Named>>::apply(&mut opening, key.clone(), text.clone());
    let placed = <Opening as Keyed<Opened, Named>>::placed(&mut opening, key.clone(), Opened::default());
    let stepped = <Opening as Keyed<Opened, Named>>::apply(&mut opening, key.clone(), text);
    let absent = <Opening as Keyed<Absent, Named>>::taken(&mut opening, &key);
    let shut = Shut { turns: Ordinal::default().next() };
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
