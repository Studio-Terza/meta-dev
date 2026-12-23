use std::collections::BTreeMap;

use console_ports::Shown;
use design_messages::{Cursors, Reach, SessionCursors, SessionRecords};
use file_ports::{Bytes, Joint, Size, Text};
use json_derive::Ours;
use machine::{Boxed, Commit, Driven, Edge, Ended, Fetch, File, List, ReadFrom, Refusal};
use machine_derive::{Driven, Edge, State};
use newtype_derive::{Newtype, Serialize};
use pipeline::Measure;
use store_ports::Written;
use toml_derive::Configured;
use toml_ports::Configured;
use transcript_ports::{Authorship, Cursor, Kind, Read, SessionId};

use super::super::persistence::Persistence;
use super::super::{Ground, Transcripts};
use crate::Outcome;
use crate::cli::failure::Failure;
use crate::cli::request::Encoded;
use crate::cli::request::ignored::Ignored;
use crate::cli::uttered::Uttered;
use invariants::Ignoring;
use number_ports::Count;

#[derive(Debug)]
struct Lifted {
    end: ReadTo,
    records: SessionRecords,
}

#[derive(Debug)]
struct ReadTo {
    session: SessionId,
    cursor: Cursor,
}

#[derive(Newtype, Serialize, Clone, Debug)]
struct Named(Text);

#[derive(Ours, serde::Serialize, Debug)]
struct Reached {
    session: Named,
    read_to: Named,
}

#[derive(Ours, serde::Serialize, Debug)]
struct Counted {
    counted: Named,
    count: Count,
}

#[derive(Ours, serde::Serialize, Debug)]
struct Ingested {
    ends: Vec<Reached>,
    authorship: Vec<Counted>,
    unrecognised: Vec<Counted>,
    written: Count,
}

#[derive(Configured, serde::Deserialize, Debug)]
#[configured("ingest.toml")]
struct Batch {
    sessions: Count,
}

#[derive(Clone, Debug)]
pub struct Resumed {
    session: SessionId,
    cursor: Cursor,
    file: File,
    reach: Reach,
}

#[derive(Debug)]
pub struct Survey {
    pub list: List,
    pub reach: Reach,
    pub nesting: Nesting,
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

#[derive(newtype_derive::Measure, Debug, Default)]
pub struct Tally {
    ends: Vec<ReadTo>,
    authorship: BTreeMap<Authorship, Count>,
    unrecognised: BTreeMap<Kind, Count>,
    written: Written,
}

#[derive(Debug)]
pub struct Ingest;

#[derive(Driven, Debug)]
pub enum Chunked<K: Edge<Result<Tally, Failure>>>
where
    K::Next: Driven,
{
    Ended(K::Next),
    Reading(Boxed<Reading<K>>),
}

#[derive(Debug, Edge)]
#[edge(on = Result<Tally, Failure>, to = Ended<Result<Uttered, Failure>>, by = Told::told)]
pub struct Told(pub Outcome);

#[derive(State, Debug)]
#[state(Next = Descending<K>, by = Ingest::listing)]
pub struct Listing<K: Edge<Result<Tally, Failure>>>
where
    K::Next: Driven,
{
    #[asks]
    cursors: Option<Fetch<SessionCursors>>,
    #[asks]
    transcripts: Vec<List>,
    reaches: Vec<Scope>,
    persistence: Persistence,
    then: K,
}

#[derive(State, Debug)]
#[state(Next = Reading<K>, by = Ingest::descending)]
pub struct Descending<K: Edge<Result<Tally, Failure>>>
where
    K::Next: Driven,
{
    #[asks]
    subagents: Vec<List>,
    known: Cursors,
    sessions: Result<Vec<Resumed>, Failure>,
    persistence: Persistence,
    then: K,
}

#[derive(State, Debug)]
#[state(Next = Committing<K>, by = Ingest::reading)]
pub struct Reading<K: Edge<Result<Tally, Failure>>>
where
    K::Next: Driven,
{
    #[asks]
    reads: Vec<ReadFrom>,
    sessions: Result<Vec<Resumed>, Failure>,
    rest: Vec<Vec<Resumed>>,
    held: Tally,
    persistence: Persistence,
    then: K,
}

#[derive(State, Debug)]
#[state(Next = Chunked<K>, by = Ingest::committing)]
pub struct Committing<K: Edge<Result<Tally, Failure>>>
where
    K::Next: Driven,
{
    #[asks]
    commits: Vec<Commit>,
    tally: Result<Tally, Failure>,
    rest: Vec<Vec<Resumed>>,
    persistence: Persistence,
    then: K,
}

impl Ingest {
    pub fn begun<K: Edge<Result<Tally, Failure>>>(ground: &Ground, persistence: Persistence, then: K) -> Listing<K>
    where
        K::Next: Driven,
    {
        let list = ground.listing(Transcripts::Workspace);
        Ingest::over(vec![Survey { list, reach: Reach::Workspace, nesting: Nesting::Flat }], persistence, then)
    }

    pub fn over<K: Edge<Result<Tally, Failure>>>(surveys: Vec<Survey>, persistence: Persistence, then: K) -> Listing<K>
    where
        K::Next: Driven,
    {
        let cursors = (persistence == Persistence::File).then_some(Fetch(SessionCursors));
        let reaches = surveys.iter().map(|survey| Scope { reach: survey.reach, nesting: survey.nesting }).collect();
        let transcripts = surveys.into_iter().map(|survey| survey.list).collect();
        Listing { cursors, transcripts, reaches, persistence, then }
    }

    pub fn listing<K: Edge<Result<Tally, Failure>>>(
        state: Listing<K>,
        cursors: Option<Result<Cursors, Refusal>>,
        listed: Vec<Result<Vec<File>, Refusal>>,
    ) -> Descending<K>
    where
        K::Next: Driven,
    {
        let Listing { reaches, persistence, then, .. } = state;
        let resumed = cursors.unwrap_or_else(|| Ok(Cursors::default())).map_err(Failure::Refused);
        let found: Result<(Cursors, Vec<Resumed>, Vec<List>), Failure> = resumed.and_then(|known| {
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
            Ok((known, sessions, subagents)) => {
                Descending { subagents, known, sessions: Ok(sessions), persistence, then }
            }
            Err(failure) => Descending {
                subagents: Vec::new(),
                known: Cursors::default(),
                sessions: Err(failure),
                persistence,
                then,
            },
        }
    }

    pub fn descending<K: Edge<Result<Tally, Failure>>>(
        state: Descending<K>,
        listed: Vec<Result<Vec<File>, Refusal>>,
    ) -> Reading<K>
    where
        K::Next: Driven,
    {
        let Descending { known, sessions, persistence, then, .. } = state;
        let nested = listed
            .into_iter()
            .filter_map(|files| files.ignoring(Ignored::Unnested))
            .flatten()
            .filter_map(move |file| Resumed::of(&known, file, Reach::Foreign));
        let batches = sessions.and_then(|top| {
            let every: Vec<Resumed> = top.into_iter().chain(nested).collect();
            Ok(Batch::configured().map_err(Failure::Unconfigured)?.sessions.chunked(&every))
        });
        Ingest::batched(batches, Tally::default(), persistence, then)
    }

    fn batched<K: Edge<Result<Tally, Failure>>>(
        batches: Result<Vec<Vec<Resumed>>, Failure>,
        held: Tally,
        persistence: Persistence,
        then: K,
    ) -> Reading<K>
    where
        K::Next: Driven,
    {
        let (sessions, rest) =
            match batches.map(|each| each.split_first().map(|(first, rest)| (first.clone(), rest.to_vec()))) {
                Ok(parted) => {
                    let (taken, later) = parted.unwrap_or_default();
                    (Ok(taken), later)
                }
                Err(failure) => (Err(failure), Vec::new()),
            };
        let reads = sessions.iter().flatten().map(Resumed::read).collect();
        Reading { reads, sessions, rest, held, persistence, then }
    }

    pub fn reading<K: Edge<Result<Tally, Failure>>>(
        state: Reading<K>,
        read: Vec<Result<Bytes, Refusal>>,
    ) -> Committing<K>
    where
        K::Next: Driven,
    {
        let Reading { sessions, rest, held, persistence, then, .. } = state;
        let lifted = sessions.and_then(|resumed| {
            let each = resumed.into_iter().zip(read).map(|(Resumed { session, cursor: start, reach, .. }, bytes)| {
                let complete = Read::complete(&bytes.map_err(Failure::Refused)?, start);
                let cursor = complete.reached(|reached| reached);
                let lifted = SessionRecords::read(&session, &complete, reach);
                Ok((cursor != start).then_some(Lifted { end: ReadTo { session, cursor }, records: lifted }))
            });
            each.collect::<Result<Vec<Option<Lifted>>, Failure>>()
        });
        let grown = match lifted {
            Ok(each) => each,
            Err(failure) => {
                return Committing { commits: Vec::new(), tally: Err(failure), rest: Vec::new(), persistence, then };
            }
        };
        let chunk = grown.iter().flatten().map(|Lifted { end, records }| Tally::read(end, records));
        let tally = Tally::total([held].into_iter().chain(chunk));
        let commits: Vec<Commit> =
            grown.into_iter().flatten().map(|Lifted { records, .. }| Commit::of(records)).collect();
        match persistence {
            Persistence::File => Committing { commits, tally: Ok(tally), rest, persistence, then },
            Persistence::DryRun => {
                let counted = Written::new(Count::of(commits.iter().flat_map(Commit::statements)));
                let written = Written::total([tally.written, counted]);
                Committing { commits: Vec::new(), tally: Ok(Tally { written, ..tally }), rest, persistence, then }
            }
        }
    }

    pub fn committing<K: Edge<Result<Tally, Failure>>>(
        state: Committing<K>,
        committed: Vec<Result<Written, Refusal>>,
    ) -> Chunked<K>
    where
        K::Next: Driven,
    {
        let Committing { tally, rest, persistence, then, .. } = state;
        let written = committed.into_iter().collect::<Result<Vec<Written>, Refusal>>().map_err(Failure::Refused);
        let summed = written.and_then(|counts| {
            let held = tally?;
            Ok(Tally { written: Written::total(counts.into_iter().chain([held.written])), ..held })
        });
        match summed {
            Ok(held) if !rest.is_empty() => {
                Chunked::Reading(Boxed::new(Ingest::batched(Ok(rest), held, persistence, then)))
            }
            Ok(_) | Err(_) => Chunked::Ended(then.take(summed)),
        }
    }
}

impl Resumed {
    fn of(cursors: &Cursors, file: File, reach: Reach) -> Option<Resumed> {
        let session = file.at(|at| SessionId::transcript(&at))?;
        Some(Resumed { cursor: cursors.resuming(&session), session, file, reach })
    }

    fn read(&self) -> ReadFrom {
        ReadFrom(self.file.clone(), Size::from(self.cursor))
    }
}

impl Tally {
    fn read(end: &ReadTo, records: &SessionRecords) -> Tally {
        let authorship = Count::grouped(records.authors());
        let unrecognised = Count::grouped(records.unrecognised().iter().cloned());
        let ends = vec![ReadTo { session: end.session.clone(), cursor: end.cursor }];
        Tally { ends, authorship, unrecognised, written: Written::default() }
    }
}

impl Told {
    fn told(self, tally: Result<Tally, Failure>) -> Ended<Result<Uttered, Failure>> {
        Ended(tally.map(|read| Uttered::new(read.shown(), Ok(self.0))))
    }
}

impl Tally {
    fn shown(&self) -> Shown {
        let reached = |end: &ReadTo| Reached {
            session: Named(Text::told(&end.session)),
            read_to: Named(Text::told(&end.cursor)),
        };
        let ingested = Ingested {
            ends: self.ends.iter().map(reached).collect(),
            authorship: self
                .authorship
                .iter()
                .map(|(author, count)| Counted { counted: Named(Text::told(author)), count: *count })
                .collect(),
            unrecognised: self
                .unrecognised
                .iter()
                .map(|(kind, count)| Counted { counted: Named(Text::told(kind)), count: *count })
                .collect(),
            written: self.written.counted(|count| count),
        };
        Encoded::of(&ingested).shown(Joint::Lines)
    }
}
