use file_ports::Location;
use invariants::Ignoring;
use machine::{Commit, Ended, Fetch, List, ReadFrom, Refusal, State, Step};
use machine_derive::{Asking, Next};
use store_ports::Written;
use transcript_ports::{Reach, Read, ReadTo, SessionCursors, SessionId, SessionRecords};

use super::{Pulling, Tallying};
use crate::cli::failure::Failure;
use crate::cli::request::Ground;
use crate::cli::request::ignored::Ignored;
use crate::cli::uttered::Uttered;

#[derive(Debug)]
pub struct Survey {
    list: List,
    reach: Reach,
}

#[derive(Debug)]
struct Resumed {
    from: ReadTo,
    file: Location,
    reach: Reach,
}

#[derive(Next, Debug)]
pub enum Chunked<'ground> {
    Reading(Reading<'ground>),
    Pulling(Pulling<'ground>),
    Ended(Ended<Result<Uttered, Failure>>),
}

#[derive(Asking, Debug)]
pub struct Listing<'ground> {
    #[asks]
    cursors: Fetch<SessionCursors>,
    #[asks]
    transcripts: Vec<List>,
    reaches: Vec<Reach>,
    then: Tallying<'ground>,
}

#[derive(Asking, Debug)]
pub struct Descending<'ground> {
    #[asks]
    subagents: Vec<List>,
    known: Vec<ReadTo>,
    sessions: Vec<Resumed>,
    then: Tallying<'ground>,
}

#[derive(Asking, Debug)]
pub struct Reading<'ground> {
    #[asks]
    reads: Vec<ReadFrom>,
    sessions: Vec<Resumed>,
    rest: Vec<Resumed>,
    then: Tallying<'ground>,
}

#[derive(Asking, Debug)]
pub struct Committing<'ground> {
    #[asks]
    commits: Vec<Commit>,
    rest: Vec<Resumed>,
    then: Tallying<'ground>,
}

impl Survey {
    pub fn new(list: List, reach: Reach) -> Survey {
        Survey { list, reach }
    }
}

impl<'ground> Listing<'ground> {
    pub fn new(surveys: Vec<Survey>, then: Tallying<'ground>) -> Listing<'ground> {
        let (transcripts, reaches) = surveys.into_iter().map(|survey| (survey.list, survey.reach)).unzip();
        Listing { cursors: Fetch::new(SessionCursors), transcripts, reaches, then }
    }
}

impl<'ground> State for Listing<'ground> {
    type Next = Step<Descending<'ground>, Result<Uttered, Failure>>;

    fn next(self, ListingAsks { cursors, transcripts: listed }: Self::Answer) -> Self::Next {
        let Listing { reaches, then, .. } = self;
        let files = listed.into_iter().collect::<Result<Vec<Vec<Location>>, Refusal>>();
        match cursors.and_then(|known| Ok((known, files?))) {
            Ok((known, found)) => {
                let subagents = found.iter().flatten().filter_map(Ground::subagents).collect();
                let placed = reaches.into_iter().zip(found);
                let sessions = placed.flat_map(|(reach, entries)| {
                    entries.into_iter().filter_map(|file| Resumed::of(&known, file, reach)).collect::<Vec<Resumed>>()
                });
                Step::Next(Descending { subagents, sessions: sessions.collect(), known, then })
            }
            Err(refused) => Step::Ended(Ended::new(Err(Failure::Refused(refused)))),
        }
    }
}

impl<'ground> State for Descending<'ground> {
    type Next = Reading<'ground>;

    fn next(self, listed: Self::Answer) -> Reading<'ground> {
        let Descending { known, sessions, then, .. } = self;
        let nested = listed
            .into_iter()
            .filter_map(|files| files.ignoring(Ignored::Unnested))
            .flatten()
            .filter_map(|file| Resumed::of(&known, file, Reach::Foreign));
        Reading::chunked(sessions.into_iter().chain(nested).collect(), then)
    }
}

impl<'ground> Reading<'ground> {
    const CHUNK: usize = 64;

    fn chunked(mut sessions: Vec<Resumed>, then: Tallying<'ground>) -> Reading<'ground> {
        let rest = sessions.split_off(Reading::CHUNK.min(sessions.len()));
        Reading { reads: sessions.iter().map(Resumed::read).collect(), sessions, rest, then }
    }
}

impl<'ground> State for Reading<'ground> {
    type Next = Step<Committing<'ground>, Result<Uttered, Failure>>;

    fn next(self, read: Self::Answer) -> Self::Next {
        let Reading { sessions, rest, then, .. } = self;
        let grown = sessions.into_iter().zip(read).filter_map(|(Resumed { from, reach, .. }, bytes)| {
            let complete = bytes.map(|text| from.complete(&text));
            let records = |lines: Read| {
                let to = lines.reached(&from)?;
                Some(Commit::of(SessionRecords::new(lines, to, reach)))
            };
            complete.map(records).transpose()
        });
        match grown.collect::<Result<Vec<Commit>, Refusal>>() {
            Ok(commits) => Step::Next(Committing { commits, rest, then }),
            Err(refused) => Step::Ended(Ended::new(Err(Failure::Refused(refused)))),
        }
    }
}

impl<'ground> State for Committing<'ground> {
    type Next = Chunked<'ground>;

    fn next(self, committed: Self::Answer) -> Chunked<'ground> {
        let Committing { rest, then, .. } = self;
        match (committed.into_iter().collect::<Result<Vec<Written>, Refusal>>(), rest.first()) {
            (Err(refused), _) => Chunked::Ended(Ended::new(Err(Failure::Refused(refused)))),
            (Ok(_written), Some(_later)) => Chunked::Reading(Reading::chunked(rest, then)),
            (Ok(_written), None) => Chunked::Pulling(then.pulling()),
        }
    }
}

impl Resumed {
    fn of(known: &[ReadTo], file: Location, reach: Reach) -> Option<Resumed> {
        let session = SessionId::transcript(&file)?;
        Some(Resumed { from: ReadTo::from(session).resumed(known), file, reach })
    }

    fn read(&self) -> ReadFrom {
        self.from.reading(self.file.clone())
    }
}
