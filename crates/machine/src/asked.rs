use std::fmt;
use std::string::FromUtf8Error;
use std::time::Duration;

use console_ports::{Argument, Shown};
use dispatch_ports::{Call, Complained, Output, Printed, Ran};
use file_ports::{Bytes, Kind, Location, Size, Text};
use newtype::Newtype;
use newtype_derive::{Deserialize, Display, Newtype};
use pipeline::Measure;
use store_ports::Value;
use timer_ports::{Due, Elapsed, Pause, Timeout, Wall};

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
    bytes: Bytes,
    quiet: Elapsed,
}

#[derive(Newtype, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct File(Location);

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
    Tailed { text: Recording, touched: Minutes },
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
pub struct Say(Shown);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fanned<R>(Vec<R>);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Read(File);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadFrom(File, Size);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tail(File, Size, Timeout);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stat(File);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct List(File);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Make(File);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Write(File, Text);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Append(File, Text);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lock(File);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unlock(File);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spawn {
    program: Program,
    arguments: Vec<Word>,
    directory: File,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Written;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spawned {
    ran: Ran,
    took: Elapsed,
    ended: Wall,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exit {
    Passed,
    Failed,
}

impl From<&Argument> for File {
    fn from(argument: &Argument) -> File {
        File(Location::new(argument.as_os_str()))
    }
}

impl Answered {
    #[must_use]
    pub fn ran(&self) -> Option<&Ran> {
        self.spawned().first().into_iter().flatten().next()
    }

    #[must_use]
    pub fn took(&self) -> Elapsed {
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

    #[must_use]
    pub fn split(&self, asked: &[Asked]) -> Vec<Answered> {
        let leaves = match self {
            Answered::All(leaves) => leaves.clone(),
            single => vec![single.clone()],
        };
        let split = asked.iter().scan(leaves.as_slice(), |rest, child| {
            let width = if let Asked::All(each) = child { each.len() } else { 1 };
            let (taken, left) = rest.split_at_checked(width).unwrap_or((rest, &[]));
            *rest = left;
            let Asked::All(_) = child else { return Some(taken.first().cloned().unwrap_or_else(Answered::idle)) };
            Some(Answered::All(taken.to_vec()))
        });
        split.collect()
    }

    #[must_use]
    pub fn idle() -> Answered {
        Answered::All(Vec::new())
    }
}

impl Tailed {
    const FOLLOWER: u8 = 0b1000_0000;
    const FOLLOWED: u8 = 0b1011_1111;

    pub(crate) fn new(bytes: Bytes, quiet: Elapsed) -> Tailed {
        Tailed { bytes, quiet }
    }

    pub fn text(&self) -> Result<Text, FromUtf8Error> {
        let follows = |byte: &u8| matches!(byte, Tailed::FOLLOWER..=Tailed::FOLLOWED);
        String::from_utf8(self.bytes.read().iter().copied().skip_while(follows).collect()).map(Text::new)
    }

    #[must_use]
    pub fn due(&self, limit: Timeout) -> Due {
        if self.quiet < Elapsed::from(limit) { Due::Pending } else { Due::Passed }
    }
}

impl Spawned {
    #[must_use]
    pub fn exit(&self) -> Exit {
        match self.ran {
            Ran::Succeeded(_) => Exit::Passed,
            Ran::Failed(..) | Ran::Overdue => Exit::Failed,
        }
    }

    #[must_use]
    pub fn spent(&self, start: Option<Wall>) -> Option<Elapsed> {
        match start {
            Some(earlier) => (earlier <= self.ended).then(|| self.ended.since(earlier)),
            None => Some(self.took),
        }
    }
}

impl Say {
    #[must_use]
    pub fn new(line: Shown) -> Say {
        Say(line)
    }
}

impl<R> Fanned<R> {
    #[must_use]
    pub fn new(requests: Vec<R>) -> Fanned<R> {
        Fanned(requests)
    }
}

impl Read {
    #[must_use]
    pub fn new(file: File) -> Read {
        Read(file)
    }
}

impl ReadFrom {
    #[must_use]
    pub fn new(file: File, from: Size) -> ReadFrom {
        ReadFrom(file, from)
    }
}

impl Tail {
    #[must_use]
    pub fn new(file: File, length: Size, bound: Timeout) -> Tail {
        Tail(file, length, bound)
    }
}

impl Stat {
    #[must_use]
    pub fn new(file: File) -> Stat {
        Stat(file)
    }
}

impl List {
    #[must_use]
    pub fn new(directory: File) -> List {
        List(directory)
    }
}

impl Make {
    #[must_use]
    pub fn new(directory: File) -> Make {
        Make(directory)
    }
}

impl Write {
    #[must_use]
    pub fn new(file: File, text: Text) -> Write {
        Write(file, text)
    }
}

impl Append {
    #[must_use]
    pub fn new(file: File, text: Text) -> Append {
        Append(file, text)
    }
}

impl fmt::Display for Write {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0.0.display())
    }
}

impl fmt::Display for Append {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0.0.display())
    }
}

impl Lock {
    #[must_use]
    pub fn new(file: File) -> Lock {
        Lock(file)
    }

    #[must_use]
    pub fn unlock(&self) -> Unlock {
        Unlock(self.0.clone())
    }
}

impl Unlock {
    #[must_use]
    pub fn new(file: File) -> Unlock {
        Unlock(file)
    }
}

impl Spawn {
    #[must_use]
    pub fn new(program: Program, arguments: Vec<Word>, directory: File) -> Spawn {
        Spawn { program, arguments, directory }
    }
}

impl Refusal {
    #[must_use]
    pub fn said(reason: impl fmt::Display) -> Refusal {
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
    #[must_use]
    pub fn calls(self) -> Vec<Call> {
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

    #[must_use]
    pub fn leaves(self) -> Vec<Asked> {
        let Asked::All(each) = self else { return vec![self] };
        each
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
    type Answer = Result<Spawned, Refusal>;

    fn asked(&self, _: Wall) -> Asked {
        let arguments = self.arguments.iter().map(|word| word.0.clone()).collect();
        let call = Call::new(self.program.0.clone(), arguments, self.directory.0.clone(), Timeout::new(u32::MAX));
        Asked::Ran(vec![call.printing(Output::Inherited)])
    }

    fn heard(&self, answered: &Answered, now: Wall) -> Result<Spawned, Refusal> {
        let first = answered.spawned().first().cloned().unwrap_or(Err(Refusal::Unrecorded));
        first.map(|ran| Spawned { ran, took: answered.took(), ended: now })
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
            Recorded::Tailed { text, touched } => {
                let quiet = Elapsed::from(Duration::from_secs(touched.0.saturating_mul(60)));
                Answered::Tailed(Ok(Tailed::new(Bytes::new(text.0.into_bytes()), quiet)))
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
