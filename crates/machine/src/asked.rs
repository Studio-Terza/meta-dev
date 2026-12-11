use std::time::Duration;

use console_ports::Shown;
use dispatch_ports::{Call, Complained, Output, Printed, Ran};
use file_ports::{
    Bytes, Directory, FileFailure, Filed, Files, Kind, Location, LockFailure, Locked, Naming, Size, Stamp, Text,
    Trailing,
};
use newtype::{Deserialize, Display, Newtype};
use pipeline::Measure;
use store_ports::Value;
use timer_ports::{Elapsed, Pause, Timeout, Wall};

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
    Committed(Result<store_ports::Written, Refusal>),
    All(Vec<Answered>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tailed {
    pub bytes: Bytes,
    pub aged: Aged,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Aged {
    born: Elapsed,
    touched: Elapsed,
}

#[derive(Newtype, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct File(Location);

impl File {
    pub fn placed(&self, placed: impl Fn(&Location) -> Location) -> Shown {
        Shown::said(placed(&self.0).display())
    }

    pub fn at<Held>(&self, built: impl FnOnce(Location) -> Held) -> Held {
        built(self.0.clone())
    }

    #[must_use]
    pub fn folder(&self, named: &Location) -> Option<List> {
        let folded = self.0.name(Naming::Extension).is_none();
        folded.then(|| List(File::new(self.0.join(named.as_os_str()))))
    }

    pub(crate) fn read(&self, files: &impl Files) -> Result<Bytes, FileFailure> {
        files.read(&self.0)
    }

    pub(crate) fn read_from(&self, files: &impl Files, from: Size) -> Result<Bytes, FileFailure> {
        files.read_from(&self.0, from)
    }

    pub(crate) fn tail(&self, files: &impl Files, last: Size) -> Result<Trailing, FileFailure> {
        files.tail(&self.0, last)
    }

    pub(crate) fn kind(&self, files: &impl Files) -> Kind {
        files.kind(&self.0)
    }

    pub(crate) fn entries(&self, files: &impl Files) -> Result<Vec<Location>, FileFailure> {
        files.entries(&self.0)
    }

    pub(crate) fn made(&self, files: &impl Files) -> Result<Directory, FileFailure> {
        files.create_directories(&self.0)
    }

    pub(crate) fn written(&self, files: &impl Files, bytes: Bytes) -> Result<Filed, FileFailure> {
        files.write(&self.0, bytes)
    }

    pub(crate) fn appended(&self, files: &impl Files, bytes: &Bytes) -> Result<Filed, FileFailure> {
        files.append(&self.0, bytes)
    }

    pub(crate) fn locked(&self, files: &impl Files) -> Result<Locked, LockFailure> {
        files.lock(&self.0)
    }
}

#[derive(Newtype, Display, Clone, Debug, PartialEq, Eq)]
pub struct Reason(String);

#[derive(Newtype, Clone, Debug, PartialEq, Eq)]
pub struct Program(String);

#[derive(Newtype, Clone, Debug, PartialEq, Eq)]
pub struct Word(String);

#[derive(Newtype, Deserialize, Clone, Debug, PartialEq, Eq)]
struct Recording(String);

#[derive(Newtype, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
struct Seconds(u64);

#[derive(Newtype, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
struct Minutes(u64);

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    #[error("{0}")]
    Said(Reason),
    #[error("nothing was recorded")]
    Unrecorded,
    #[error("it does not exist")]
    Missing,
    #[error("another holder has the lock")]
    Taken,
}

#[derive(Debug, serde::Deserialize)]
enum Recorded {
    Succeeded(Recording),
    SucceededAfter(Seconds),
    Failed(Recording),
    Refused(Recording),
    Overdue,
    Unrun,
    Unstarted(Recording),
    Paused(Seconds),
    Said,
    Read(Recording),
    Unreadable(Recording),
    Written,
    Unwritable(Recording),
    Missing,
    Taken,
    Tailed { text: Recording, born: Minutes, touched: Minutes },
    Kind(Kinded),
    Listed(Vec<Recording>),
    Rows(Vec<Vec<Cell>>),
    Committed(Changed),
    All(Vec<Answered>),
}

#[derive(Newtype, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
struct Changed(usize);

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
    pub program: Program,
    pub arguments: Vec<Word>,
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
        self.spawned().first().into_iter().flatten().next()
    }

    pub(crate) fn took(&self) -> Elapsed {
        match self {
            Answered::Ran(took, _) | Answered::Waited(took) => *took,
            Answered::All(each) => Elapsed::total(each.iter().map(Answered::took)),
            Answered::Filed(_)
            | Answered::Tailed(_)
            | Answered::Kind(_)
            | Answered::Listed(_)
            | Answered::Rows(_)
            | Answered::Committed(_) => Elapsed::default(),
        }
    }

    fn spawned(&self) -> &[Result<Ran, Refusal>] {
        let Answered::Ran(_, ran) = self else { return &[] };
        ran
    }

    fn filed(&self) -> Result<Bytes, Refusal> {
        let Answered::Filed(filed) = self else { return Err(Refusal::Unrecorded) };
        filed.clone()
    }

    pub(crate) fn refused(&self) -> Refusal {
        let Answered::Filed(Err(refused)) = self else { return Refusal::Unrecorded };
        refused.clone()
    }

    pub(crate) fn split(&self, asked: &[Asked]) -> Vec<Answered> {
        let Answered::All(leaves) = self else { return vec![self.clone()] };
        let split = asked.iter().scan(leaves.as_slice(), |rest, child| {
            let width = if let Asked::All(each) = child { each.len() } else { 1 };
            let (taken, left) = rest.split_at_checked(width).unwrap_or((rest, &[]));
            *rest = left;
            let Asked::All(_) = child else { return Some(taken.first().cloned().unwrap_or_else(Answered::idle)) };
            Some(Answered::All(taken.to_vec()))
        });
        split.collect()
    }

    pub(crate) fn idle() -> Answered {
        Answered::All(Vec::new())
    }
}

impl Aged {
    pub(crate) fn new(born: Elapsed, touched: Elapsed) -> Aged {
        Aged { born, touched }
    }

    fn recorded(born: Minutes, touched: Minutes) -> Aged {
        let aged = |minutes: Minutes| Elapsed::from(Duration::from_secs(minutes.0.saturating_mul(60)));
        Aged::new(aged(born), aged(touched))
    }

    pub fn made<Held>(self, built: impl FnOnce(Elapsed, Elapsed) -> Held) -> Held {
        built(self.born, self.touched)
    }

    #[must_use]
    pub fn within(self, stamp: Stamp, limit: Elapsed) -> Option<Stamp> {
        Some(stamp).filter(|held| self.since(*held) < limit)
    }

    fn since(self, stamp: Stamp) -> Elapsed {
        match stamp {
            Stamp::Born => self.born,
            Stamp::Touched => self.touched,
        }
    }
}

impl Refusal {
    #[must_use]
    pub fn said(reason: impl std::fmt::Display) -> Refusal {
        Refusal::Said(Reason(reason.to_string()))
    }
}

impl From<file_ports::FileFailure> for Refusal {
    fn from(failure: file_ports::FileFailure) -> Refusal {
        match failure {
            file_ports::FileFailure::Missing(_) => Refusal::Missing,
            file_ports::FileFailure::Failed(source) => Refusal::said(source),
        }
    }
}

impl From<file_ports::LockFailure> for Refusal {
    fn from(failure: file_ports::LockFailure) -> Refusal {
        match failure {
            file_ports::LockFailure::Taken => Refusal::Taken,
            file_ports::LockFailure::Failed(failed) => Refusal::from(failed),
        }
    }
}

impl Asked {
    pub(crate) fn calls(self) -> Vec<Call> {
        match self {
            Asked::Ran(calls) => calls,
            Asked::All(asked) => asked.into_iter().flat_map(Asked::calls).collect(),
            Asked::Paused(_)
            | Asked::Said(_)
            | Asked::Read(_)
            | Asked::ReadFrom(..)
            | Asked::Tailed(..)
            | Asked::Statted(_)
            | Asked::Listed(_)
            | Asked::Made(_)
            | Asked::Wrote(..)
            | Asked::Appended(..)
            | Asked::Fetched(_)
            | Asked::Committed(_)
            | Asked::Locked(_)
            | Asked::Unlocked(_) => Vec::new(),
        }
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
        Asked::Ran(self.0.iter().flat_map(|request| request.asked(now).calls()).collect())
    }

    fn heard(&self, answered: &Answered, now: Wall) -> Vec<R::Answer> {
        let each = answered.spawned().iter().map(|ran| Answered::Ran(answered.took(), vec![ran.clone()]));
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
        self.iter().zip(answered.split(&asked)).map(|(request, one)| request.heard(&one, now)).collect()
    }
}

impl<A: Request, B: Request> Request for Both<A, B> {
    type Answer = Both<A::Answer, B::Answer>;

    fn asked(&self, now: Wall) -> Asked {
        Asked::gathered(vec![self.0.asked(now), self.1.asked(now)])
    }

    fn heard(&self, answered: &Answered, now: Wall) -> Both<A::Answer, B::Answer> {
        let split = answered.split(&[self.0.asked(now), self.1.asked(now)]);
        let idle = Answered::idle();
        let (first, rest) = split.split_first().unwrap_or((&idle, &[]));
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
        let bytes = answered.filed()?;
        String::from_utf8(bytes.read().to_vec()).map(Text::new).map_err(Refusal::said)
    }
}

impl Request for ReadFrom {
    type Answer = Result<Bytes, Refusal>;

    fn asked(&self, _: Wall) -> Asked {
        Asked::ReadFrom(self.0.clone(), self.1)
    }

    fn heard(&self, answered: &Answered, _: Wall) -> Result<Bytes, Refusal> {
        answered.filed()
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
        answered.filed().map(|_filed| Written)
    }
}

impl Request for Write {
    type Answer = Result<Written, Refusal>;

    fn asked(&self, _: Wall) -> Asked {
        Asked::Wrote(self.0.clone(), self.1.clone())
    }

    fn heard(&self, answered: &Answered, _: Wall) -> Result<Written, Refusal> {
        answered.filed().map(|_filed| Written)
    }
}

impl Request for Append {
    type Answer = Result<Written, Refusal>;

    fn asked(&self, _: Wall) -> Asked {
        Asked::Appended(self.0.clone(), self.1.clone())
    }

    fn heard(&self, answered: &Answered, _: Wall) -> Result<Written, Refusal> {
        answered.filed().map(|_filed| Written)
    }
}

impl Request for Lock {
    type Answer = Result<Written, Refusal>;

    fn asked(&self, _: Wall) -> Asked {
        Asked::Locked(self.0.clone())
    }

    fn heard(&self, answered: &Answered, _: Wall) -> Result<Written, Refusal> {
        answered.filed().map(|_filed| Written)
    }
}

impl Request for Unlock {
    type Answer = Result<Written, Refusal>;

    fn asked(&self, _: Wall) -> Asked {
        Asked::Unlocked(self.0.clone())
    }

    fn heard(&self, answered: &Answered, _: Wall) -> Result<Written, Refusal> {
        answered.filed().map(|_filed| Written)
    }
}

impl Request for Spawn {
    type Answer = Spawned;

    fn asked(&self, _: Wall) -> Asked {
        let arguments = self.arguments.iter().map(|word| word.0.clone()).collect();
        let call = Call::new(self.program.0.clone(), arguments, self.directory.0.clone(), Timeout::new(u32::MAX));
        Asked::Ran(vec![call.printing(Output::Inherited)])
    }

    fn heard(&self, answered: &Answered, now: Wall) -> Spawned {
        let ran = answered.spawned().first().cloned().unwrap_or(Err(Refusal::Unrecorded));
        Spawned { ran, took: answered.took(), ended: now }
    }
}

impl From<Recorded> for Answered {
    fn from(recorded: Recorded) -> Answered {
        let ran = |ran: Result<Ran, Refusal>| Answered::Ran(Elapsed::default(), vec![ran]);
        match recorded {
            Recorded::Succeeded(printed) => ran(Ok(Ran::Succeeded(Printed::new(printed.0)))),
            Recorded::SucceededAfter(seconds) => Answered::Ran(
                Elapsed::from(Duration::from_secs(seconds.0)),
                vec![Ok(Ran::Succeeded(Printed::default()))],
            ),
            Recorded::Failed(printed) => ran(Ok(Ran::Failed(Printed::new(printed.0), Complained::default()))),
            Recorded::Refused(complained) => ran(Ok(Ran::Failed(Printed::default(), Complained::new(complained.0)))),
            Recorded::Overdue => ran(Ok(Ran::Overdue)),
            Recorded::Unrun => ran(Err(Refusal::Unrecorded)),
            Recorded::Unstarted(said) => ran(Err(Refusal::Said(Reason(said.0)))),
            Recorded::Paused(seconds) => Answered::Waited(Elapsed::from(Duration::from_secs(seconds.0))),
            Recorded::Said => Answered::Waited(Elapsed::default()),
            Recorded::Read(text) => Answered::Filed(Ok(Bytes::new(text.0.into_bytes()))),
            Recorded::Unreadable(said) | Recorded::Unwritable(said) => {
                Answered::Filed(Err(Refusal::Said(Reason(said.0))))
            }
            Recorded::Written => Answered::Filed(Ok(Bytes::default())),
            Recorded::Missing => Answered::Filed(Err(Refusal::Missing)),
            Recorded::Taken => Answered::Filed(Err(Refusal::Taken)),
            Recorded::Tailed { text, born, touched } => {
                let bytes = Bytes::new(text.0.into_bytes());
                Answered::Tailed(Ok(Tailed { bytes, aged: Aged::recorded(born, touched) }))
            }
            Recorded::Kind(kinded) => Answered::Kind(Kind::from(kinded)),
            Recorded::Listed(paths) => {
                Answered::Listed(Ok(paths.into_iter().map(|path| File(Location::from(path.0))).collect()))
            }
            Recorded::Rows(rows) => {
                Answered::Rows(Ok(rows.into_iter().map(|row| row.into_iter().map(Value::from).collect()).collect()))
            }
            Recorded::Committed(rows) => Answered::Committed(Ok(store_ports::Written::new(rows.0))),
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
