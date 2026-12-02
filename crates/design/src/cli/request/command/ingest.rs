use std::collections::BTreeMap;
use std::fmt;

use console_ports::Shown;
use design_messages::{Cursors, SessionCursors, SessionRecords};
use file_ports::{Bytes, Size};
use machine::{Commit, Driven, Edge, Ended, Fetch, File, List, ReadFrom, Refusal, steps};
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
struct Lifted {
    end: ReadTo,
    records: SessionRecords,
}

#[derive(Debug)]
struct ReadTo {
    session: SessionId,
    cursor: Cursor,
}

#[derive(Debug)]
pub struct Resumed {
    session: SessionId,
    cursor: Cursor,
    file: File,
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

#[derive(Debug, Edge)]
#[edge(on = Result<Tally, Failure>, to = Ended<Result<Uttered, Failure>>, by = Told::told)]
pub struct Told(pub Outcome);

#[steps]
impl Ingest {
    pub fn begun<K: Edge<Result<Tally, Failure>>>(ground: &Ground<'_>, persistence: Persistence, then: K) -> Listing<K>
    where
        K::Next: Driven,
    {
        let cursors = (persistence == Persistence::File).then_some(Fetch(SessionCursors));
        Listing { cursors, transcripts: ground.listing(), persistence, then }
    }

    #[asks(cursors: Option<Fetch<SessionCursors>>, transcripts: List)]
    pub fn listing<K: Edge<Result<Tally, Failure>>>(
        persistence: Persistence,
        then: K,
        cursors: Option<Result<Cursors, Refusal>>,
        listed: Result<Vec<File>, Refusal>,
    ) -> Reading<K>
    where
        K::Next: Driven,
    {
        let known = cursors.unwrap_or_else(|| Ok(Cursors::default())).and_then(|resumed| Ok((resumed, listed?)));
        let sessions: Result<Vec<Resumed>, Failure> = known
            .map_err(Failure::Refused)
            .map(|(resumed, files)| files.into_iter().filter_map(|file| Resumed::of(&resumed, file)).collect());
        let reads = sessions.iter().flatten().map(Resumed::read).collect();
        Reading { reads, sessions, persistence, then }
    }

    #[asks(reads: Vec<ReadFrom>)]
    pub fn reading<K: Edge<Result<Tally, Failure>>>(
        sessions: Result<Vec<Resumed>, Failure>,
        persistence: Persistence,
        then: K,
        read: Vec<Result<Bytes, Refusal>>,
    ) -> Committing<K>
    where
        K::Next: Driven,
    {
        let lifted = sessions.and_then(|resumed| {
            let each = resumed.into_iter().zip(read).map(|(Resumed { session, cursor: start, .. }, bytes)| {
                let complete = Read::complete(bytes.map_err(Failure::Refused)?.read(), start)?;
                let cursor = complete.cursor();
                let lines: Vec<Line> = complete.into_iter().collect();
                let lifted = SessionRecords::read(&session, cursor, &lines);
                Ok((cursor != start).then_some(Lifted { end: ReadTo { session, cursor }, records: lifted }))
            });
            each.collect::<Result<Vec<Option<Lifted>>, Failure>>()
        });
        let grown = match lifted {
            Ok(each) => each,
            Err(failure) => return Committing { commits: Vec::new(), tally: Err(failure), then },
        };
        let tally = Tally::total(grown.iter().flatten().map(|Lifted { end, records }| Tally::read(end, records)));
        let commits: Vec<Commit> =
            grown.into_iter().flatten().map(|Lifted { records, .. }| Commit::of(records)).collect();
        match persistence {
            Persistence::File => Committing { commits, tally: Ok(tally), then },
            Persistence::DryRun => {
                let written = Written::new(commits.iter().map(|commit| commit.statements().len()).sum());
                Committing { commits: Vec::new(), tally: Ok(Tally { written, ..tally }), then }
            }
        }
    }

    #[asks(commits: Vec<Commit>)]
    pub fn committing<K: Edge<Result<Tally, Failure>>>(
        tally: Result<Tally, Failure>,
        then: K,
        committed: Vec<Result<Written, Refusal>>,
    ) -> K::Next
    where
        K::Next: Driven,
    {
        let written = committed.into_iter().collect::<Result<Vec<Written>, Refusal>>().map_err(Failure::Refused);
        then.take(written.and_then(|counts| {
            let held = tally?;
            Ok(Tally { written: Written::total(counts.into_iter().chain([held.written])), ..held })
        }))
    }
}

impl Resumed {
    fn of(cursors: &Cursors, file: File) -> Option<Resumed> {
        let session = SessionId::transcript(file.inner())?;
        Some(Resumed { cursor: cursors.resuming(&session), session, file })
    }

    fn read(&self) -> ReadFrom {
        ReadFrom(self.file.clone(), Size::new(self.cursor.into_inner().position()))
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
        Ended(tally.map(|read| Uttered::new(Shown::said(read), Ok(self.0))))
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
