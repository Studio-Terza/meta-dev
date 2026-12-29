use std::fmt;
use std::string::FromUtf8Error;
use std::time::Duration;

use console_ports::Shown;
use dispatch_ports::{Call, Complained, Output, Printed, Ran};
use file_ports::{Bytes, Kind, Location, Root, Size, Text};
use newtype::Newtype;
use newtype_derive::{Deserialize, Display, Newtype};
use store_ports::Value;
use timer_ports::{Due, Elapsed, Pause, Timeout, Wall};

use crate::statement::{Cell, Statement};

pub trait Request {
    type Answer;

    fn asked(&self, now: Wall) -> Vec<Asked>;

    fn heard(&self, answered: &[Answered], now: Wall) -> Self::Answer;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asked {
    Ran(Vec<Call>),
    Paused(Pause),
    Said(Shown),
    Read(Location),
    ReadFrom(Location, Size),
    Tailed(Location, Size, Timeout),
    Statted(Location),
    Listed(Root),
    Made(Location),
    Wrote(Location, Text),
    Appended(Location, Text),
    Fetched(Statement),
    Committed(Vec<Statement>),
    Locked(Location),
    Unlocked(Location),
}

#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
#[serde(from = "Recorded")]
pub enum Answered {
    Ran(Elapsed, Vec<Result<Ran, Refusal>>),
    Waited(Elapsed),
    Filed(Bytes),
    Tailed(Tailed),
    Kind(Kind),
    Listed(Vec<Location>),
    Rows(Vec<Vec<Value>>),
    Committed(store_ports::Written),
    Refused(Refusal),
}

#[derive(Debug)]
pub struct Hearing<'answers> {
    answered: &'answers [Answered],
    now: Wall,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tailed {
    bytes: Bytes,
    quiet: Elapsed,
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
    Tailed { text: Recording, touched: Minutes },
    Kind(Kinded),
    Listed(Vec<Recording>),
    Rows(Vec<Vec<Cell>>),
    Committed(Changed),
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
pub struct Read(Location);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadFrom(Location, Size);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tail(Location, Size, Timeout);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stat(Location);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct List(Root);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Make(Location);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Write(Location, Text);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Append(Location, Text);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lock(Location);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unlock(Location);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spawn {
    program: Program,
    arguments: Vec<Word>,
    directory: Location,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Written;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spawned {
    ran: Ran,
    began: Wall,
    ended: Wall,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exit {
    Passed,
    Failed,
}

impl Answered {
    pub(crate) fn heard<Told>(
        answered: &[Answered],
        told: impl Fn(&Answered) -> Option<Told>,
    ) -> Result<Told, Refusal> {
        match answered.first() {
            Some(Answered::Refused(refused)) => Err(refused.clone()),
            Some(first) => told(first).ok_or(Refusal::Unrecorded),
            None => Err(Refusal::Unrecorded),
        }
    }
}

impl<'answers> Hearing<'answers> {
    #[must_use]
    pub fn new(answered: &'answers [Answered], now: Wall) -> Hearing<'answers> {
        Hearing { answered, now }
    }

    pub fn heard<R: Request>(&mut self, request: &R) -> R::Answer {
        let width = request.asked(self.now).len();
        let (own, rest) = self.answered.split_at_checked(width).unwrap_or((self.answered, &[]));
        self.answered = rest;
        request.heard(own, self.now)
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
    pub fn spent(&self, since: Option<Wall>) -> Option<Elapsed> {
        let began = since.unwrap_or(self.began);
        (began <= self.ended).then(|| self.ended.since(began))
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
    pub fn new(file: Location) -> Read {
        Read(file)
    }
}

impl ReadFrom {
    #[must_use]
    pub fn new(file: Location, from: Size) -> ReadFrom {
        ReadFrom(file, from)
    }
}

impl Tail {
    #[must_use]
    pub fn new(file: Location, length: Size, bound: Timeout) -> Tail {
        Tail(file, length, bound)
    }
}

impl Stat {
    #[must_use]
    pub fn new(file: Location) -> Stat {
        Stat(file)
    }
}

impl List {
    #[must_use]
    pub fn new(directory: Root) -> List {
        List(directory)
    }
}

impl Make {
    #[must_use]
    pub fn new(directory: Location) -> Make {
        Make(directory)
    }
}

impl Write {
    #[must_use]
    pub fn new(file: Location, text: Text) -> Write {
        Write(file, text)
    }
}

impl Append {
    #[must_use]
    pub fn new(file: Location, text: Text) -> Append {
        Append(file, text)
    }
}

impl fmt::Display for Write {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0.display())
    }
}

impl fmt::Display for Append {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0.display())
    }
}

impl Lock {
    #[must_use]
    pub fn new(file: Location) -> Lock {
        Lock(file)
    }

    #[must_use]
    pub fn unlock(&self) -> Unlock {
        Unlock(self.0.clone())
    }
}

impl Unlock {
    #[must_use]
    pub fn new(file: Location) -> Unlock {
        Unlock(file)
    }
}

impl Spawn {
    #[must_use]
    pub fn new(program: Program, arguments: Vec<Word>, directory: Location) -> Spawn {
        Spawn { program, arguments, directory }
    }
}

impl Written {
    fn heard(answered: &[Answered]) -> Result<Written, Refusal> {
        Answered::heard(answered, |told| if let Answered::Filed(_filed) = told { Some(Written) } else { None })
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

impl From<store_ports::StoreFailure> for Refusal {
    fn from(failure: store_ports::StoreFailure) -> Refusal {
        Refusal::said(failure)
    }
}

impl Request for Pause {
    type Answer = Wall;

    fn asked(&self, _: Wall) -> Vec<Asked> {
        vec![Asked::Paused(*self)]
    }

    fn heard(&self, _: &[Answered], now: Wall) -> Wall {
        now
    }
}

impl Request for Say {
    type Answer = Wall;

    fn asked(&self, _: Wall) -> Vec<Asked> {
        vec![Asked::Said(self.0.clone())]
    }

    fn heard(&self, _: &[Answered], now: Wall) -> Wall {
        now
    }
}

impl<R: Request> Request for Fanned<R> {
    type Answer = Vec<R::Answer>;

    fn asked(&self, now: Wall) -> Vec<Asked> {
        let each = self.0.iter().flat_map(|request| request.asked(now));
        let calls = each.filter_map(|asked| if let Asked::Ran(calls) = asked { Some(calls) } else { None });
        vec![Asked::Ran(calls.flatten().collect())]
    }

    fn heard(&self, answered: &[Answered], now: Wall) -> Vec<R::Answer> {
        let Some(Answered::Ran(took, ran)) = answered.first() else { return Vec::new() };
        let each = ran.iter().map(|one| [Answered::Ran(*took, vec![one.clone()])]);
        self.0.iter().zip(each).map(|(request, single)| request.heard(&single, now)).collect()
    }
}

impl<R: Request> Request for Vec<R> {
    type Answer = Vec<R::Answer>;

    fn asked(&self, now: Wall) -> Vec<Asked> {
        self.iter().flat_map(|request| request.asked(now)).collect()
    }

    fn heard(&self, answered: &[Answered], now: Wall) -> Vec<R::Answer> {
        let mut hearing = Hearing::new(answered, now);
        self.iter().map(|request| hearing.heard(request)).collect()
    }
}

impl<R: Request> Request for Option<R> {
    type Answer = Option<R::Answer>;

    fn asked(&self, now: Wall) -> Vec<Asked> {
        self.as_ref().map_or_default(|request| request.asked(now))
    }

    fn heard(&self, answered: &[Answered], now: Wall) -> Option<R::Answer> {
        self.as_ref().map(|request| request.heard(answered, now))
    }
}

impl Request for Read {
    type Answer = Result<Text, Refusal>;

    fn asked(&self, _: Wall) -> Vec<Asked> {
        vec![Asked::Read(self.0.clone())]
    }

    fn heard(&self, answered: &[Answered], _: Wall) -> Result<Text, Refusal> {
        let read = Answered::heard(answered, |told| match told {
            Answered::Filed(bytes) => Some(String::from_utf8(bytes.read().to_vec())),
            _ => None,
        });
        read?.map(Text::new).map_err(Refusal::said)
    }
}

impl Request for ReadFrom {
    type Answer = Result<Bytes, Refusal>;

    fn asked(&self, _: Wall) -> Vec<Asked> {
        vec![Asked::ReadFrom(self.0.clone(), self.1)]
    }

    fn heard(&self, answered: &[Answered], _: Wall) -> Result<Bytes, Refusal> {
        Answered::heard(answered, |told| if let Answered::Filed(bytes) = told { Some(bytes.clone()) } else { None })
    }
}

impl Request for Tail {
    type Answer = Result<Tailed, Refusal>;

    fn asked(&self, _: Wall) -> Vec<Asked> {
        vec![Asked::Tailed(self.0.clone(), self.1, self.2)]
    }

    fn heard(&self, answered: &[Answered], _: Wall) -> Result<Tailed, Refusal> {
        Answered::heard(answered, |told| if let Answered::Tailed(tailed) = told { Some(tailed.clone()) } else { None })
    }
}

impl Request for Stat {
    type Answer = Kind;

    fn asked(&self, _: Wall) -> Vec<Asked> {
        vec![Asked::Statted(self.0.clone())]
    }

    fn heard(&self, answered: &[Answered], _: Wall) -> Kind {
        if let Some(Answered::Kind(kind)) = answered.first() { *kind } else { Kind::Missing }
    }
}

impl Request for List {
    type Answer = Result<Vec<Location>, Refusal>;

    fn asked(&self, _: Wall) -> Vec<Asked> {
        vec![Asked::Listed(self.0.clone())]
    }

    fn heard(&self, answered: &[Answered], _: Wall) -> Result<Vec<Location>, Refusal> {
        Answered::heard(answered, |told| if let Answered::Listed(listed) = told { Some(listed.clone()) } else { None })
    }
}

impl Request for Make {
    type Answer = Result<Written, Refusal>;

    fn asked(&self, _: Wall) -> Vec<Asked> {
        vec![Asked::Made(self.0.clone())]
    }

    fn heard(&self, answered: &[Answered], _: Wall) -> Result<Written, Refusal> {
        Written::heard(answered)
    }
}

impl Request for Write {
    type Answer = Result<Written, Refusal>;

    fn asked(&self, _: Wall) -> Vec<Asked> {
        vec![Asked::Wrote(self.0.clone(), self.1.clone())]
    }

    fn heard(&self, answered: &[Answered], _: Wall) -> Result<Written, Refusal> {
        Written::heard(answered)
    }
}

impl Request for Append {
    type Answer = Result<Written, Refusal>;

    fn asked(&self, _: Wall) -> Vec<Asked> {
        vec![Asked::Appended(self.0.clone(), self.1.clone())]
    }

    fn heard(&self, answered: &[Answered], _: Wall) -> Result<Written, Refusal> {
        Written::heard(answered)
    }
}

impl Request for Lock {
    type Answer = Result<Written, Refusal>;

    fn asked(&self, _: Wall) -> Vec<Asked> {
        vec![Asked::Locked(self.0.clone())]
    }

    fn heard(&self, answered: &[Answered], _: Wall) -> Result<Written, Refusal> {
        Written::heard(answered)
    }
}

impl Request for Unlock {
    type Answer = Result<Written, Refusal>;

    fn asked(&self, _: Wall) -> Vec<Asked> {
        vec![Asked::Unlocked(self.0.clone())]
    }

    fn heard(&self, answered: &[Answered], _: Wall) -> Result<Written, Refusal> {
        Written::heard(answered)
    }
}

impl Request for Spawn {
    type Answer = Result<Spawned, Refusal>;

    fn asked(&self, _: Wall) -> Vec<Asked> {
        let arguments = self.arguments.iter().map(|word| word.0.clone()).collect();
        let call = Call::new(self.program.0.clone(), arguments, self.directory.clone(), Timeout::new(u32::MAX));
        vec![Asked::Ran(vec![call.printing(Output::Inherited)])]
    }

    fn heard(&self, answered: &[Answered], now: Wall) -> Result<Spawned, Refusal> {
        let Some(Answered::Ran(took, each)) = answered.first() else { return Err(Refusal::Unrecorded) };
        let first = each.first().cloned().unwrap_or(Err(Refusal::Unrecorded));
        first.map(|ran| Spawned { ran, began: now.before(*took), ended: now })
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
            Recorded::Read(text) => Answered::Filed(Bytes::new(text.0.into_bytes())),
            Recorded::Unreadable(said) | Recorded::Unwritable(said) => Answered::Refused(Refusal::Said(Reason(said.0))),
            Recorded::Written => Answered::Filed(Bytes::default()),
            Recorded::Missing => Answered::Refused(Refusal::Missing),
            Recorded::Taken => Answered::Refused(Refusal::Taken),
            Recorded::Tailed { text, touched } => {
                let quiet = Elapsed::from(Duration::from_secs(touched.0.saturating_mul(60)));
                Answered::Tailed(Tailed::new(Bytes::new(text.0.into_bytes()), quiet))
            }
            Recorded::Kind(kinded) => Answered::Kind(Kind::from(kinded)),
            Recorded::Listed(paths) => Answered::Listed(paths.into_iter().map(|path| Location::from(path.0)).collect()),
            Recorded::Rows(rows) => {
                Answered::Rows(rows.into_iter().map(|row| row.into_iter().map(Value::from).collect()).collect())
            }
            Recorded::Committed(rows) => Answered::Committed(store_ports::Written::new(rows.0)),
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
