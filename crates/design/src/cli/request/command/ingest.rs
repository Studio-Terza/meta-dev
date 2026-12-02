use std::collections::BTreeMap;
use std::fmt;

use console_ports::Shown;
use design_messages::{Cursors, SessionCursors, SessionRecords};
use file_ports::Bytes;
use machine::{Commit, Driven, Edge, Ended, Fetch, File, List, Next, ReadFrom, Refusal, State};
use newtype::Wrapping;
use pipeline::Measure;
use store_ports::Written;
use transcript_ports::{Authorship, Cursor, Kind, Line, Read, SessionId};

use super::super::Ground;
use super::super::persistence::Persistence;
use crate::Outcome;
use crate::cli::Count;
use crate::cli::failure::Failure;
use crate::cli::uttered::Uttered;

#[derive(Debug)]
struct ReadTo {
    session: SessionId,
    cursor: Cursor,
}

pipeline::measured! {
    #[derive(Debug)]
    pub struct Tally {
        ends: Vec<ReadTo>,
        authorship: BTreeMap<Authorship, Count>,
        unrecognised: BTreeMap<Kind, Count>,
        written: Written,
    }
}

#[derive(Debug)]
pub struct Ingest;

#[derive(Clone, Copy, Debug, Edge)]
#[edge(on = Result<Tally, Failure>, to = Ended<Result<Uttered, Failure>>, by = Told::told)]
pub struct Told;

#[derive(Next, Debug)]
pub enum Listed<K: Edge<Result<Tally, Failure>>>
where
    K::Next: Driven,
{
    Reading(Reading<K>),
    Done(K::Next),
}

#[derive(State, Debug)]
#[state(to = Listed<K>, by = Listing::listed)]
pub struct Listing<K: Edge<Result<Tally, Failure>>>
where
    K::Next: Driven,
{
    #[asks]
    asks: (Option<Fetch<SessionCursors>>, List),
    persistence: Persistence,
    then: K,
}

#[derive(State, Debug)]
#[state(to = Committing<K>, by = Reading::read)]
pub struct Reading<K: Edge<Result<Tally, Failure>>>
where
    K::Next: Driven,
{
    #[asks]
    reads: Vec<ReadFrom>,
    sessions: Vec<(SessionId, Cursor)>,
    persistence: Persistence,
    then: K,
}

#[derive(State, Debug)]
#[state(to = K::Next, by = Committing::committed)]
pub struct Committing<K: Edge<Result<Tally, Failure>>>
where
    K::Next: Driven,
{
    #[asks]
    commits: Vec<Commit>,
    tally: Result<Tally, Failure>,
    then: K,
}

impl Ingest {
    pub fn begun<K: Edge<Result<Tally, Failure>>>(ground: &Ground<'_>, persistence: Persistence, then: K) -> Listing<K>
    where
        K::Next: Driven,
    {
        let cursors = (persistence == Persistence::File).then_some(Fetch(SessionCursors));
        Listing { asks: (cursors, List(ground.transcripts().file())), persistence, then }
    }
}

impl<K: Edge<Result<Tally, Failure>>> Listing<K>
where
    K::Next: Driven,
{
    fn listed(self, (cursors, listed): (Option<Result<Cursors, Refusal>>, Result<Vec<File>, Refusal>)) -> Listed<K> {
        let Listing { persistence, then, .. } = self;
        match cursors.unwrap_or_else(|| Ok(Cursors::default())).and_then(|cursors| Ok((cursors, listed?))) {
            Ok((cursors, files)) => {
                let named = files.into_iter().filter_map(|file| Some((SessionId::transcript(file.inner())?, file)));
                let (sessions, reads) = named
                    .map(|(session, file)| {
                        let cursor = cursors.resuming(&session);
                        ((session, cursor), ReadFrom(file, cursor.into_inner().position()))
                    })
                    .unzip();
                Listed::Reading(Reading { reads, sessions, persistence, then })
            }
            Err(refused) => Listed::Done(then.take(Err(Failure::Refused(refused)))),
        }
    }
}

impl<K: Edge<Result<Tally, Failure>>> Reading<K>
where
    K::Next: Driven,
{
    fn read(self, read: Vec<Result<Bytes, Refusal>>) -> Committing<K> {
        let Reading { sessions, persistence, then, .. } = self;
        let records = sessions.into_iter().zip(read).map(|((session, start), bytes)| {
            let read = Read::complete(bytes.map_err(Failure::Refused)?.read(), start)?;
            let cursor = read.cursor();
            let lines: Vec<Line> = read.into_iter().collect();
            let records = SessionRecords::read(&session, cursor, &lines);
            Ok((cursor != start).then_some((ReadTo { session, cursor }, records)))
        });
        match records.collect::<Result<Vec<Option<(ReadTo, SessionRecords)>>, Failure>>() {
            Ok(read) => {
                let tally = Tally::total(read.iter().flatten().map(|(end, records)| Tally::read(end, records)));
                let commits: Vec<Commit> =
                    read.into_iter().flatten().map(|(_end, records)| Commit::of(records)).collect();
                match persistence {
                    Persistence::File => Committing { commits, tally: Ok(tally), then },
                    Persistence::DryRun => {
                        let written = Written::new(commits.iter().map(|commit| commit.statements().len()).sum());
                        Committing { commits: Vec::new(), tally: Ok(Tally { written, ..tally }), then }
                    }
                }
            }
            Err(failure) => Committing { commits: Vec::new(), tally: Err(failure), then },
        }
    }
}

impl<K: Edge<Result<Tally, Failure>>> Committing<K>
where
    K::Next: Driven,
{
    fn committed(self, committed: Vec<Result<Written, Refusal>>) -> K::Next {
        let written = committed.into_iter().collect::<Result<Vec<Written>, Refusal>>().map_err(Failure::Refused);
        let tally = written.and_then(|written| Ok(Tally { written: Written::total(written), ..self.tally? }));
        self.then.take(tally)
    }
}

impl Tally {
    fn read(end: &ReadTo, records: &SessionRecords) -> Tally {
        let authorship = BTreeMap::total(records.authors().map(|author| BTreeMap::from([(author, Count::new(1))])));
        let unrecognised =
            BTreeMap::total(records.unrecognised().iter().map(|kind| BTreeMap::from([(kind.clone(), Count::new(1))])));
        let ends = vec![ReadTo { session: end.session.clone(), cursor: end.cursor }];
        Tally { ends, authorship, unrecognised, written: Written::default() }
    }
}

impl Told {
    fn told(self, tally: Result<Tally, Failure>) -> Ended<Result<Uttered, Failure>> {
        Ended(tally.map(|read| Uttered::new(Shown::said(read), Ok(Outcome::Ingested))))
    }
}

impl fmt::Display for Tally {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.ends.iter().try_for_each(|end| writeln!(formatter, "session {} read to {}", end.session, end.cursor))?;
        self.authorship.iter().try_for_each(|(author, count)| writeln!(formatter, "authorship {author} {count}"))?;
        self.unrecognised.iter().try_for_each(|(kind, count)| writeln!(formatter, "unrecognised {kind} {count}"))?;
        writeln!(formatter, "written {}", Count::new(self.written.into_inner()))
    }
}
