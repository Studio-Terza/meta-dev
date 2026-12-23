use std::fmt;

use console_ports::Shown;
use dispatch_ports::{Call, Output, Ran};
use file_ports::{Bytes, FileFailure, Kind, Location, LockFailure, Size, Text};
use newtype_derive::Newtype;
use number_ports::Count;
use store_ports::{Value, Written as Stored};
use timer_ports::{Elapsed, Minutes, Pause, Timeout, Wall};

use crate::statement::{Cell, Statement};

pub trait Request {
    type Answer;

    fn asked(&self, now: Wall) -> Asked;

    fn heard(&self, answered: &Answered, now: Wall) -> Self::Answer;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asked {
    Ran(Vec<Call>),
    Paused(Pause),
    Said(Shown),
    Read(File),
    ReadFrom(File, Size),
    Tailed(File, Size, Timeout),
    Statted(File),
    Listed(File),
    Made(File),
    Wrote(File, Text),
    Appended(File, Text),
    Fetched(Statement),
    Committed(Vec<Statement>),
    Locked(File),
    Unlocked(File),
    All(Vec<Asked>),
}

#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
#[serde(from = "Recorded")]
pub enum Answered {
    Ran(Elapsed, Vec<Result<Ran, Refusal>>),
    Waited(Elapsed),
    Filed(Result<Bytes, Refusal>),
    Tailed(Result<Tailed, Refusal>),
    Kind(Kind),
    Listed(Result<Vec<File>, Refusal>),
    Rows(Result<Vec<Vec<Value>>, Refusal>),
    Committed(Result<Stored, Refusal>),
    All(Vec<Answered>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tailed {
    pub bytes: Bytes,
    pub aged: Aged,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Aged {
    pub born: Elapsed,
    pub touched: Elapsed,
}

#[derive(Newtype, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct File(Location);

impl File {
    pub fn at<Held>(&self, built: impl FnOnce(Location) -> Held) -> Held {
        built(self.0.clone())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    #[error("{0}")]
    Said(Text),
    #[error("nothing was recorded")]
    Unrecorded,
    #[error("it does not exist")]
    Missing,
    #[error("another holder has the lock")]
    Taken,
}

#[derive(Debug, serde::Deserialize)]
enum Recorded {
    Succeeded(Text),
    SucceededAfter(Elapsed),
    Failed(Text),
    Refused(Text),
    Overdue,
    Unrun,
    Unstarted(Text),
    Paused(Elapsed),
    Said,
    Read(Text),
    Unreadable(Text),
    Written,
    Unwritable(Text),
    Missing,
    Taken,
    Tailed { text: Text, born: Minutes, touched: Minutes },
    Kind(Kinded),
    Listed(Vec<Location>),
    Rows(Vec<Vec<Cell>>),
    Committed(Count),
    All(Vec<Answered>),
}

#[derive(Clone, Copy, Debug, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
enum Kinded {
    File,
    Directory,
    Link,
    Missing,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Say(pub Shown);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fanned<R>(pub Vec<R>);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Both<A, B>(pub A, pub B);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Read(pub File);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadFrom(pub File, pub Size);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tail(pub File, pub Size, pub Timeout);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stat(pub File);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct List(pub File);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Make(pub File);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Write(pub File, pub Text);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Append(pub File, pub Text);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lock(pub File);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unlock(pub File);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spawn {
    pub program: Text,
    pub arguments: Vec<Text>,
    pub directory: File,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Written;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spawned {
    pub ran: Result<Ran, Refusal>,
    pub took: Elapsed,
    pub ended: Wall,
}

impl Answered {
    #[must_use]
    pub fn ran(&self) -> Option<&Ran> {
        let Answered::Ran(_, ran) = self else { return None };
        ran.iter().take(1).flatten().next()
    }

    pub(crate) fn ended(&self, now: Wall) -> Wall {
        match self {
            Answered::Ran(took, _) | Answered::Waited(took) => now.after(*took),
            Answered::All(each) => {
                let ends = each.iter().scan(now, |at, one| {
                    *at = one.ended(*at);
                    Some(*at)
                });
                ends.last().unwrap_or(now)
            }
            Answered::Filed(_)
            | Answered::Tailed(_)
            | Answered::Kind(_)
            | Answered::Listed(_)
            | Answered::Rows(_)
            | Answered::Committed(_) => now,
        }
    }

    fn spawned(&self, ended: Wall) -> Vec<Spawned> {
        let Answered::Ran(took, each) = self else { return Vec::new() };
        each.iter().map(|ran| Spawned { ran: ran.clone(), took: *took, ended }).collect()
    }

    fn filed<Held>(&self, read: impl FnOnce(&Bytes) -> Held) -> Result<Held, Refusal> {
        let Answered::Filed(filed) = self else { return Err(Refusal::Unrecorded) };
        filed.as_ref().map(read).map_err(Refusal::clone)
    }

    pub(crate) fn refused(&self) -> Refusal {
        let Answered::Filed(Err(refused)) = self else { return Refusal::Unrecorded };
        refused.clone()
    }

    pub(crate) fn idle() -> Answered {
        Answered::All(Vec::new())
    }
}

impl Refusal {
    #[must_use]
    pub fn said(reason: impl fmt::Display) -> Refusal {
        Refusal::Said(Text::told(&reason))
    }
}

impl From<FileFailure> for Refusal {
    fn from(failure: FileFailure) -> Refusal {
        match failure {
            FileFailure::Missing(_) => Refusal::Missing,
            FileFailure::Failed(source) => Refusal::said(source),
        }
    }
}

impl From<LockFailure> for Refusal {
    fn from(failure: LockFailure) -> Refusal {
        match failure {
            LockFailure::Taken => Refusal::Taken,
            LockFailure::Failed(failed) => Refusal::from(failed),
        }
    }
}

impl Asked {
    fn parted(asked: &[Asked], answered: &Answered) -> Vec<Answered> {
        let Answered::All(leaves) = answered else { return vec![answered.clone()] };
        let parted = asked.iter().scan(leaves.as_slice(), |rest, child| {
            let width = if let Asked::All(each) = child { each.len() } else { 1 };
            let (taken, left) = rest.split_at_checked(width).unwrap_or((rest, &[]));
            *rest = left;
            let Asked::All(_) = child else { return Some(taken.first().cloned().unwrap_or_else(Answered::idle)) };
            Some(Answered::All(taken.to_vec()))
        });
        parted.collect()
    }
}

impl Request for Pause {
    type Answer = Wall;

    fn asked(&self, _: Wall) -> Asked {
        Asked::Paused(*self)
    }

    fn heard(&self, _: &Answered, now: Wall) -> Wall {
        now
    }
}

impl Request for Say {
    type Answer = Wall;

    fn asked(&self, _: Wall) -> Asked {
        Asked::Said(self.0.clone())
    }

    fn heard(&self, _: &Answered, now: Wall) -> Wall {
        now
    }
}

impl<R: Request> Request for Fanned<R> {
    type Answer = Vec<R::Answer>;

    fn asked(&self, now: Wall) -> Asked {
        let calls = self.0.iter().flat_map(|request| request.asked(now).leaves()).flat_map(|leaf| {
            let Asked::Ran(calls) = leaf else { return Vec::new() };
            calls
        });
        Asked::Ran(calls.collect())
    }

    fn heard(&self, answered: &Answered, now: Wall) -> Vec<R::Answer> {
        let each = answered.spawned(now).into_iter().map(|one| Answered::Ran(one.took, vec![one.ran]));
        self.0.iter().zip(each).map(|(request, single)| request.heard(&single, now)).collect()
    }
}

impl<R: Request> Request for Vec<R> {
    type Answer = Vec<R::Answer>;

    fn asked(&self, now: Wall) -> Asked {
        Asked::gathered(self.iter().map(|request| request.asked(now)).collect())
    }

    fn heard(&self, answered: &Answered, now: Wall) -> Vec<R::Answer> {
        let asked: Vec<Asked> = self.iter().map(|request| request.asked(now)).collect();
        self.iter().zip(Asked::parted(&asked, answered)).map(|(request, one)| request.heard(&one, now)).collect()
    }
}

impl<A: Request, B: Request> Request for Both<A, B> {
    type Answer = Both<A::Answer, B::Answer>;

    fn asked(&self, now: Wall) -> Asked {
        Asked::gathered(vec![self.0.asked(now), self.1.asked(now)])
    }

    fn heard(&self, answered: &Answered, now: Wall) -> Both<A::Answer, B::Answer> {
        let parted = Asked::parted(&[self.0.asked(now), self.1.asked(now)], answered);
        let idle = Answered::idle();
        let (first, rest) = parted.split_first().unwrap_or((&idle, &[]));
        Both(self.0.heard(first, now), self.1.heard(rest.first().unwrap_or(&idle), now))
    }
}

impl<R: Request> Request for Option<R> {
    type Answer = Option<R::Answer>;

    fn asked(&self, now: Wall) -> Asked {
        self.as_ref().map_or(Asked::All(Vec::new()), |request| request.asked(now))
    }

    fn heard(&self, answered: &Answered, now: Wall) -> Option<R::Answer> {
        self.as_ref().map(|request| request.heard(answered, now))
    }
}

impl Asked {
    #[must_use]
    pub fn gathered(each: Vec<Asked>) -> Asked {
        Asked::All(each.into_iter().flat_map(Asked::leaves).collect())
    }

    pub fn leaves(self) -> impl Iterator<Item = Asked> {
        let Asked::All(each) = self else { return vec![self].into_iter() };
        each.into_iter()
    }
}

impl Request for Read {
    type Answer = Result<Text, Refusal>;

    fn asked(&self, _: Wall) -> Asked {
        Asked::Read(self.0.clone())
    }

    fn heard(&self, answered: &Answered, _: Wall) -> Result<Text, Refusal> {
        answered.filed(|bytes| Text::try_from(bytes))?.map_err(Refusal::said)
    }
}

impl Request for ReadFrom {
    type Answer = Result<Bytes, Refusal>;

    fn asked(&self, _: Wall) -> Asked {
        Asked::ReadFrom(self.0.clone(), self.1)
    }

    fn heard(&self, answered: &Answered, _: Wall) -> Result<Bytes, Refusal> {
        answered.filed(Bytes::clone)
    }
}

impl Request for Tail {
    type Answer = Result<Tailed, Refusal>;

    fn asked(&self, _: Wall) -> Asked {
        Asked::Tailed(self.0.clone(), self.1, self.2)
    }

    fn heard(&self, answered: &Answered, _: Wall) -> Result<Tailed, Refusal> {
        let Answered::Tailed(tailed) = answered else { return Err(answered.refused()) };
        tailed.clone()
    }
}

impl Request for Stat {
    type Answer = Kind;

    fn asked(&self, _: Wall) -> Asked {
        Asked::Statted(self.0.clone())
    }

    fn heard(&self, answered: &Answered, _: Wall) -> Kind {
        let Answered::Kind(kind) = answered else { return Kind::Missing };
        *kind
    }
}

impl Request for List {
    type Answer = Result<Vec<File>, Refusal>;

    fn asked(&self, _: Wall) -> Asked {
        Asked::Listed(self.0.clone())
    }

    fn heard(&self, answered: &Answered, _: Wall) -> Result<Vec<File>, Refusal> {
        let Answered::Listed(listed) = answered else { return Err(answered.refused()) };
        listed.clone()
    }
}

impl Request for Make {
    type Answer = Result<Written, Refusal>;

    fn asked(&self, _: Wall) -> Asked {
        Asked::Made(self.0.clone())
    }

    fn heard(&self, answered: &Answered, _: Wall) -> Result<Written, Refusal> {
        answered.filed(|_filed| Written)
    }
}

impl Request for Write {
    type Answer = Result<Written, Refusal>;

    fn asked(&self, _: Wall) -> Asked {
        Asked::Wrote(self.0.clone(), self.1.clone())
    }

    fn heard(&self, answered: &Answered, _: Wall) -> Result<Written, Refusal> {
        answered.filed(|_filed| Written)
    }
}

impl Request for Append {
    type Answer = Result<Written, Refusal>;

    fn asked(&self, _: Wall) -> Asked {
        Asked::Appended(self.0.clone(), self.1.clone())
    }

    fn heard(&self, answered: &Answered, _: Wall) -> Result<Written, Refusal> {
        answered.filed(|_filed| Written)
    }
}

impl Request for Lock {
    type Answer = Result<Written, Refusal>;

    fn asked(&self, _: Wall) -> Asked {
        Asked::Locked(self.0.clone())
    }

    fn heard(&self, answered: &Answered, _: Wall) -> Result<Written, Refusal> {
        answered.filed(|_filed| Written)
    }
}

impl Request for Unlock {
    type Answer = Result<Written, Refusal>;

    fn asked(&self, _: Wall) -> Asked {
        Asked::Unlocked(self.0.clone())
    }

    fn heard(&self, answered: &Answered, _: Wall) -> Result<Written, Refusal> {
        answered.filed(|_filed| Written)
    }
}

impl Request for Spawn {
    type Answer = Spawned;

    fn asked(&self, _: Wall) -> Asked {
        let Spawn { program, arguments, directory: File(directory) } = self.clone();
        let call = Call::new(program, arguments, directory, Timeout::new(u32::MAX));
        Asked::Ran(vec![call.printing(Output::Inherited)])
    }

    fn heard(&self, answered: &Answered, now: Wall) -> Spawned {
        let unrecorded = Spawned { ran: Err(Refusal::Unrecorded), took: Elapsed::default(), ended: now };
        answered.spawned(now).into_iter().next().unwrap_or(unrecorded)
    }
}

impl From<Recorded> for Answered {
    fn from(recorded: Recorded) -> Answered {
        let ran = |ran: Result<Ran, Refusal>| Answered::Ran(Elapsed::default(), vec![ran]);
        match recorded {
            Recorded::Succeeded(printed) => ran(Ok(Ran::Succeeded(printed))),
            Recorded::SucceededAfter(took) => Answered::Ran(took, vec![Ok(Ran::Succeeded(Text::default()))]),
            Recorded::Failed(printed) => ran(Ok(Ran::Failed(printed, Text::default()))),
            Recorded::Refused(complained) => ran(Ok(Ran::Failed(Text::default(), complained))),
            Recorded::Overdue => ran(Ok(Ran::Overdue)),
            Recorded::Unrun => ran(Err(Refusal::Unrecorded)),
            Recorded::Unstarted(said) => ran(Err(Refusal::Said(said))),
            Recorded::Paused(waited) => Answered::Waited(waited),
            Recorded::Said => Answered::Waited(Elapsed::default()),
            Recorded::Read(text) => Answered::Filed(Ok(Bytes::from(&text))),
            Recorded::Unreadable(said) | Recorded::Unwritable(said) => Answered::Filed(Err(Refusal::Said(said))),
            Recorded::Written => Answered::Filed(Ok(Bytes::default())),
            Recorded::Missing => Answered::Filed(Err(Refusal::Missing)),
            Recorded::Taken => Answered::Filed(Err(Refusal::Taken)),
            Recorded::Tailed { text, born, touched } => {
                let aged = Aged { born: Elapsed::from(born), touched: Elapsed::from(touched) };
                Answered::Tailed(Ok(Tailed { bytes: Bytes::from(&text), aged }))
            }
            Recorded::Kind(kinded) => Answered::Kind(Kind::from(kinded)),
            Recorded::Listed(paths) => Answered::Listed(Ok(paths.into_iter().map(File).collect())),
            Recorded::Rows(rows) => {
                Answered::Rows(Ok(rows.into_iter().map(|row| row.into_iter().map(Value::from).collect()).collect()))
            }
            Recorded::Committed(rows) => Answered::Committed(Ok(Stored::new(rows))),
            Recorded::All(each) => Answered::All(each),
        }
    }
}

impl From<Kinded> for Kind {
    fn from(kinded: Kinded) -> Kind {
        match kinded {
            Kinded::File => Kind::File,
            Kinded::Directory => Kind::Directory,
            Kinded::Link => Kind::Link,
            Kinded::Missing => Kind::Missing,
        }
    }
}
