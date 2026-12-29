use std::collections::BTreeMap;

use console_ports::Shown;
use design_messages::{Reach, SessionRecords};
use file_ports::Size;
use json_derive::Ours;
use machine::{Boxed, Commit, Driven, Edge, Ended, Fetch, File, List, ReadFrom, Refusal, State};
use machine_derive::{Asking, Next};
use newtype::{Enumerated, Newtype, Wrapping};
use newtype_derive::{Newtype, Serialize};
use pipeline::Measure;
use store_ports::Written;
use transcript_ports::{Authorship, ReadTo, SessionCursors, SessionId};

use super::super::persistence::Persistence;
use super::super::{Ground, Transcripts};
use crate::Outcome;
use crate::cli::Count;
use crate::cli::failure::Failure;
use crate::cli::request::Encoded;
use crate::cli::request::ignored::Ignored;
use crate::cli::uttered::Uttered;
use invariants::Ignoring;

#[derive(Debug)]
struct Lifted {
    end: ReadTo,
    records: SessionRecords,
}

#[derive(Newtype, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Named(String);

#[derive(Ours, serde::Serialize, Debug)]
struct Counted {
    counted: Named,
    count: Count,
}

#[derive(Ours, serde::Serialize, Debug)]
struct Ingested {
    ends: Vec<ReadTo>,
    authorship: Vec<Counted>,
    unrecognised: Vec<Counted>,
    written: Count,
}

#[derive(Debug)]
pub struct Resumed {
    from: ReadTo,
    file: File,
    reach: Reach,
}

#[derive(Debug)]
pub struct Survey {
    list: List,
    reach: Reach,
    nesting: Nesting,
}

#[derive(Clone, Copy, Debug)]
pub struct Scope {
    reach: Reach,
    nesting: Nesting,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nesting {
    Flat,
    Subagents,
}

pipeline::measured! {
    #[derive(Debug)]
    pub struct Tally {
        ends: Vec<ReadTo>,
        authorship: BTreeMap<Authorship, Count>,
        unrecognised: BTreeMap<Named, Count>,
        written: Written,
    }
}

#[derive(Debug)]
pub struct Ingest<K> {
    persistence: Persistence,
    then: K,
}

impl<K> Ingest<K> {
    pub fn new(persistence: Persistence, then: K) -> Ingest<K> {
        Ingest { persistence, then }
    }
}

#[derive(Next, Debug)]
pub enum Chunked<K: Edge<Result<Tally, Failure>>>
where
    K::Next: Driven,
{
    Ended(K::Next),
    Reading(Boxed<Reading<K>>),
}

#[derive(Debug)]
pub struct Told(Outcome);

impl Told {
    pub fn new(outcome: Outcome) -> Told {
        Told(outcome)
    }
}

#[derive(Asking, Debug)]
pub struct Listing<K: Edge<Result<Tally, Failure>>>
where
    K::Next: Driven,
{
    #[asks]
    cursors: Option<Fetch<SessionCursors>>,
    #[asks]
    transcripts: Vec<List>,
    reaches: Vec<Scope>,
    ingest: Ingest<K>,
}

#[derive(Asking, Debug)]
pub struct Descending<K: Edge<Result<Tally, Failure>>>
where
    K::Next: Driven,
{
    #[asks]
    subagents: Vec<List>,
    known: Vec<ReadTo>,
    sessions: Result<Vec<Resumed>, Failure>,
    ingest: Ingest<K>,
}

#[derive(Asking, Debug)]
pub struct Reading<K: Edge<Result<Tally, Failure>>>
where
    K::Next: Driven,
{
    #[asks]
    reads: Vec<ReadFrom>,
    sessions: Result<Vec<Resumed>, Failure>,
    rest: Vec<Resumed>,
    held: Tally,
    ingest: Ingest<K>,
}

#[derive(Asking, Debug)]
pub struct Committing<K: Edge<Result<Tally, Failure>>>
where
    K::Next: Driven,
{
    #[asks]
    commits: Vec<Commit>,
    tally: Result<Tally, Failure>,
    rest: Vec<Resumed>,
    ingest: Ingest<K>,
}

impl<K: Edge<Result<Tally, Failure>>> Edge<&Ground> for Ingest<K>
where
    K::Next: Driven,
{
    type Next = Listing<K>;

    fn take(self, ground: &Ground) -> Listing<K> {
        let list = ground.listing(Transcripts::Workspace);
        self.take(vec![Survey { list, reach: Reach::Workspace, nesting: Nesting::Flat }])
    }
}

impl<K: Edge<Result<Tally, Failure>>> Edge<Vec<Survey>> for Ingest<K>
where
    K::Next: Driven,
{
    type Next = Listing<K>;

    fn take(self, surveys: Vec<Survey>) -> Listing<K> {
        let cursors = (self.persistence == Persistence::File).then_some(Fetch::new(SessionCursors));
        let reaches = surveys.iter().map(|survey| Scope { reach: survey.reach, nesting: survey.nesting }).collect();
        let transcripts = surveys.into_iter().map(|survey| survey.list).collect();
        Listing { cursors, transcripts, reaches, ingest: self }
    }
}

impl<K: Edge<Result<Tally, Failure>>> State for Listing<K>
where
    K::Next: Driven,
{
    type Next = Descending<K>;

    fn next(self, ListingAsks { cursors, transcripts: listed }: Self::Answer) -> Descending<K> {
        let Listing { reaches, ingest, .. } = self;
        let resumed = cursors.unwrap_or_else(|| Ok(Vec::new())).map_err(Failure::Refused);
        let found = resumed.and_then(|known| {
            let each = reaches.into_iter().zip(listed).map(|(Scope { reach, nesting }, files)| {
                let entries = files.map_err(Failure::Refused)?;
                let nested: Vec<List> = match nesting {
                    Nesting::Flat => Vec::new(),
                    Nesting::Subagents => entries.iter().filter_map(Ground::subagents).collect(),
                };
                let sessions: Vec<Resumed> =
                    entries.into_iter().filter_map(|file| Resumed::of(&known, file, reach)).collect();
                Ok((sessions, nested))
            });
            let surveyed = each.collect::<Result<Vec<(Vec<Resumed>, Vec<List>)>, Failure>>()?;
            let (sessions, nested): (Vec<Vec<Resumed>>, Vec<Vec<List>>) = surveyed.into_iter().unzip();
            Ok((known, sessions.into_iter().flatten().collect(), nested.into_iter().flatten().collect()))
        });
        match found {
            Ok((known, sessions, subagents)) => Descending { subagents, known, sessions: Ok(sessions), ingest },
            Err(failure) => Descending { subagents: Vec::new(), known: Vec::new(), sessions: Err(failure), ingest },
        }
    }
}

impl<K: Edge<Result<Tally, Failure>>> State for Descending<K>
where
    K::Next: Driven,
{
    type Next = Reading<K>;

    fn next(self, listed: Self::Answer) -> Reading<K> {
        let Descending { known, sessions, ingest, .. } = self;
        let nested = listed
            .into_iter()
            .filter_map(|files| files.ignoring(Ignored::Unnested))
            .flatten()
            .filter_map(move |file| Resumed::of(&known, file, Reach::Foreign));
        let every = sessions.map(|top| top.into_iter().chain(nested).collect());
        ingest.chunked(every, Tally::default())
    }
}

impl<K: Edge<Result<Tally, Failure>>> Ingest<K>
where
    K::Next: Driven,
{
    const CHUNK: usize = 64;

    fn chunked(self, sessions: Result<Vec<Resumed>, Failure>, held: Tally) -> Reading<K> {
        let (taken, rest) = match sessions {
            Ok(mut all) => {
                let later = all.split_off(Self::CHUNK.min(all.len()));
                (Ok(all), later)
            }
            Err(failure) => (Err(failure), Vec::new()),
        };
        let reads = taken.iter().flatten().map(Resumed::read).collect();
        Reading { reads, sessions: taken, rest, held, ingest: self }
    }
}

impl<K: Edge<Result<Tally, Failure>>> State for Reading<K>
where
    K::Next: Driven,
{
    type Next = Committing<K>;

    fn next(self, read: Self::Answer) -> Committing<K> {
        let Reading { sessions, rest, held, ingest, .. } = self;
        let lifted = sessions.and_then(|resumed| {
            let each = resumed.into_iter().zip(read).map(|(Resumed { from, reach, .. }, bytes)| {
                let complete = from.complete(bytes.map_err(Failure::Refused)?.read())?;
                let reached = complete.reached(&from);
                Ok(reached.map(|end| Lifted { end: end.clone(), records: SessionRecords::new(complete, end, reach) }))
            });
            each.collect::<Result<Vec<Option<Lifted>>, Failure>>()
        });
        let grown = match lifted {
            Ok(each) => each,
            Err(failure) => {
                return Committing { commits: Vec::new(), tally: Err(failure), rest: Vec::new(), ingest };
            }
        };
        let chunk = grown.iter().flatten().map(|Lifted { end, records }| Tally::read(end, records));
        let tally = Tally::total([held].into_iter().chain(chunk));
        let commits: Vec<Commit> =
            grown.into_iter().flatten().map(|Lifted { records, .. }| Commit::of(records)).collect();
        match ingest.persistence {
            Persistence::File => Committing { commits, tally: Ok(tally), rest, ingest },
            Persistence::DryRun => {
                let counted = Written::new(commits.iter().map(|commit| commit.statements().len()).sum());
                let written = Written::total([tally.written, counted]);
                Committing { commits: Vec::new(), tally: Ok(Tally { written, ..tally }), rest, ingest }
            }
        }
    }
}

impl<K: Edge<Result<Tally, Failure>>> State for Committing<K>
where
    K::Next: Driven,
{
    type Next = Chunked<K>;

    fn next(self, committed: Self::Answer) -> Chunked<K> {
        let Committing { tally, rest, ingest, .. } = self;
        let written = committed.into_iter().collect::<Result<Vec<Written>, Refusal>>().map_err(Failure::Refused);
        let summed = written.and_then(|counts| {
            let held = tally?;
            Ok(Tally { written: Written::total(counts.into_iter().chain([held.written])), ..held })
        });
        match summed {
            Ok(held) if !rest.is_empty() => Chunked::Reading(Boxed::new(ingest.chunked(Ok(rest), held))),
            Ok(_) | Err(_) => Chunked::Ended(ingest.then.take(summed)),
        }
    }
}

impl Survey {
    pub fn new(list: List, reach: Reach, nesting: Nesting) -> Survey {
        Survey { list, reach, nesting }
    }
}

impl Resumed {
    fn of(known: &[ReadTo], file: File, reach: Reach) -> Option<Resumed> {
        let session = SessionId::transcript(file.inner())?;
        Some(Resumed { from: ReadTo::from(session).resumed(known), file, reach })
    }

    fn read(&self) -> ReadFrom {
        ReadFrom::new(self.file.clone(), Size::new(self.from.position()))
    }
}

impl Tally {
    fn read(end: &ReadTo, records: &SessionRecords) -> Tally {
        let counted = Authorship::VARIANTS.iter().map(|author| (*author, Count::new(records.by(*author).count())));
        let authorship = counted.filter(|(_author, count)| *count != Count::default()).collect();
        let kinds = records.unrecognised().map(|line| BTreeMap::from([(Named(line.to_string()), Count::new(1))]));
        let unrecognised = BTreeMap::total(kinds);
        Tally { ends: vec![end.clone()], authorship, unrecognised, written: Written::default() }
    }
}

impl Edge<Result<Tally, Failure>> for Told {
    type Next = Ended<Result<Uttered, Failure>>;

    fn take(self, tally: Result<Tally, Failure>) -> Ended<Result<Uttered, Failure>> {
        Ended::new(tally.map(|read| Uttered::new(read.shown(), Ok(self.0))))
    }
}

impl Tally {
    fn shown(&self) -> Shown {
        let counted = |name: Named, count: &Count| Counted { counted: name, count: *count };
        let ingested = Ingested {
            ends: self.ends.clone(),
            authorship: self
                .authorship
                .iter()
                .map(|(author, count)| counted(Named(author.to_string()), count))
                .collect(),
            unrecognised: self.unrecognised.iter().map(|(kind, count)| counted(kind.clone(), count)).collect(),
            written: Count::new(*self.written.inner()),
        };
        Shown::said(format!("{}\n", Encoded::lines([&ingested]).read()))
    }
}
