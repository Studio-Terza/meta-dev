mod store;

use std::path::PathBuf;
use std::time::Duration;

use console_ports::Shown;
use dispatch_ports::{Call, Complained, Printed, Ran};
use file_ports::{Bytes, Kind, Stamp, Text};
use newtype::{Deserialize, Display, Newtype};
use timer_ports::{Deadline, Elapsed, Pause, Timeout, Wall};

use store::{Cell, Value};
pub use store::{Commit, Fetch, Statement};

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
    ReadFrom(File, u64),
    Tailed(File, u64),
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
pub struct Answered {
    took: Elapsed,
    heard: Heard,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Heard {
    Ran(Vec<Result<Ran, Refusal>>),
    Filed(Result<Bytes, Refusal>),
    Tailed(Result<(Bytes, Aged), Refusal>),
    Kind(Kind),
    Listed(Result<Vec<File>, Refusal>),
    Rows(Result<Vec<Vec<Value>>, Refusal>),
    Committed(Result<store_ports::Written, Refusal>),
    All(Vec<Answered>),
    Nothing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Aged {
    born: Elapsed,
    touched: Elapsed,
}

#[derive(Newtype, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct File(PathBuf);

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
}

#[derive(Debug, serde::Deserialize)]
enum Recorded {
    Succeeded(Recording),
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
    Tailed { text: Recording, born: Minutes, touched: Minutes },
    Kind(Kinded),
    Listed(Vec<PathBuf>),
    Rows(Vec<Vec<Cell>>),
    Committed(usize),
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
pub struct Read(pub File);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadFrom(pub File, pub u64);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tail(pub File, pub u64);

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
    pub(crate) fn new(took: Elapsed, heard: Heard) -> Answered {
        Answered { took, heard }
    }

    #[must_use]
    pub fn ran(&self) -> Option<&Ran> {
        self.spawned().first().into_iter().flatten().next()
    }

    #[must_use]
    pub fn took(&self) -> Elapsed {
        self.took
    }

    fn spawned(&self) -> &[Result<Ran, Refusal>] {
        let Heard::Ran(ran) = &self.heard else { return &[] };
        ran
    }

    fn filed(&self) -> Result<Bytes, Refusal> {
        let Heard::Filed(filed) = &self.heard else { return Err(Refusal::Unrecorded) };
        filed.clone()
    }

    fn each(&self) -> &[Answered] {
        let Heard::All(each) = &self.heard else { return &[] };
        each
    }

    fn single(&self, ran: Result<Ran, Refusal>) -> Answered {
        Answered { took: self.took, heard: Heard::Ran(vec![ran]) }
    }

    fn gathered(&self, asked: &[Asked], at: usize) -> Answered {
        let position = asked.iter().take(at).filter(|earlier| !earlier.idle()).count();
        let idle = asked.get(at).is_none_or(Asked::idle);
        let held = self.each().get(position).filter(|_asked| !idle).cloned();
        held.unwrap_or(Answered { took: self.took, heard: Heard::All(Vec::new()) })
    }

    pub(crate) fn heard(&self) -> &Heard {
        &self.heard
    }

    pub(crate) fn idle() -> Answered {
        Answered { took: Elapsed::default(), heard: Heard::All(Vec::new()) }
    }
}

impl Aged {
    pub(crate) fn new(born: Elapsed, touched: Elapsed) -> Aged {
        Aged { born, touched }
    }

    #[must_use]
    pub fn since(self, stamp: Stamp) -> Elapsed {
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
        let each = answered.spawned().iter().map(|ran| answered.single(ran.clone()));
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
        self.iter().enumerate().map(|(at, request)| request.heard(&answered.gathered(&asked, at), now)).collect()
    }
}

macro_rules! gathered {
    ($($request:ident $at:tt),+) => {
        impl<$($request: Request),+> Request for ($($request,)+) {
            type Answer = ($($request::Answer,)+);

            fn asked(&self, now: Wall) -> Asked {
                Asked::gathered(vec![$(self.$at.asked(now)),+])
            }

            fn heard(&self, answered: &Answered, now: Wall) -> Self::Answer {
                let asked = [$(self.$at.asked(now)),+];
                ($(self.$at.heard(&answered.gathered(&asked, $at), now),)+)
            }
        }
    };
}

gathered!(A 0, B 1);
gathered!(A 0, B 1, C 2);
gathered!(A 0, B 1, C 2, D 3);
gathered!(A 0, B 1, C 2, D 3, E 4);
gathered!(A 0, B 1, C 2, D 3, E 4, F 5);
gathered!(A 0, B 1, C 2, D 3, E 4, F 5, G 6);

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
    pub fn idle(&self) -> bool {
        match self {
            Asked::All(each) => each.iter().all(Asked::idle),
            Asked::Ran(_)
            | Asked::Paused(_)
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
            | Asked::Unlocked(_) => false,
        }
    }

    fn gathered(each: Vec<Asked>) -> Asked {
        Asked::All(each.into_iter().filter(|asked| !asked.idle()).collect())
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
    type Answer = Result<(Bytes, Aged), Refusal>;

    fn asked(&self, _: Wall) -> Asked {
        Asked::Tailed(self.0.clone(), self.1)
    }

    fn heard(&self, answered: &Answered, _: Wall) -> Result<(Bytes, Aged), Refusal> {
        let Heard::Tailed(tailed) = &answered.heard else { return Err(Refusal::Unrecorded) };
        tailed.clone()
    }
}

impl Request for Stat {
    type Answer = Kind;

    fn asked(&self, _: Wall) -> Asked {
        Asked::Statted(self.0.clone())
    }

    fn heard(&self, answered: &Answered, _: Wall) -> Kind {
        let Heard::Kind(kind) = &answered.heard else { return Kind::Missing };
        *kind
    }
}

impl Request for List {
    type Answer = Result<Vec<File>, Refusal>;

    fn asked(&self, _: Wall) -> Asked {
        Asked::Listed(self.0.clone())
    }

    fn heard(&self, answered: &Answered, _: Wall) -> Result<Vec<File>, Refusal> {
        let Heard::Listed(listed) = &answered.heard else { return Err(Refusal::Unrecorded) };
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

    fn asked(&self, now: Wall) -> Asked {
        let deadline = Deadline::after(now, Timeout::new(u32::MAX));
        let arguments = self.arguments.iter().map(|word| word.0.clone()).collect();
        let call = Call::new(self.program.0.clone(), arguments, self.directory.0.clone(), deadline);
        Asked::Ran(vec![call.inherited()])
    }

    fn heard(&self, answered: &Answered, now: Wall) -> Spawned {
        let ran = answered.spawned().first().cloned().unwrap_or(Err(Refusal::Unrecorded));
        Spawned { ran, took: answered.took, ended: now }
    }
}

impl From<Recorded> for Answered {
    fn from(recorded: Recorded) -> Answered {
        let ran = |ran: Result<Ran, Refusal>| Heard::Ran(vec![ran]);
        let heard = match recorded {
            Recorded::Succeeded(printed) => ran(Ok(Ran::Succeeded(Printed::new(printed.0)))),
            Recorded::Failed(printed) => ran(Ok(Ran::Failed(Printed::new(printed.0), Complained::default()))),
            Recorded::Refused(complained) => ran(Ok(Ran::Failed(Printed::default(), Complained::new(complained.0)))),
            Recorded::Overdue => ran(Ok(Ran::Overdue)),
            Recorded::Unrun => ran(Err(Refusal::Unrecorded)),
            Recorded::Unstarted(said) => ran(Err(Refusal::Said(Reason(said.0)))),
            Recorded::Paused(seconds) => {
                return Answered { took: Elapsed::from(Duration::from_secs(seconds.0)), heard: Heard::Nothing };
            }
            Recorded::Said => Heard::Nothing,
            Recorded::Read(text) => Heard::Filed(Ok(Bytes::new(text.0.into_bytes()))),
            Recorded::Unreadable(said) | Recorded::Unwritable(said) => Heard::Filed(Err(Refusal::Said(Reason(said.0)))),
            Recorded::Written => Heard::Filed(Ok(Bytes::default())),
            Recorded::Missing => Heard::Filed(Err(Refusal::Missing)),
            Recorded::Tailed { text, born, touched } => {
                let aged = |minutes: Minutes| Elapsed::from(Duration::from_secs(minutes.0.saturating_mul(60)));
                Heard::Tailed(Ok((Bytes::new(text.0.into_bytes()), Aged::new(aged(born), aged(touched)))))
            }
            Recorded::Kind(kinded) => Heard::Kind(Kind::from(kinded)),
            Recorded::Listed(paths) => Heard::Listed(Ok(paths.into_iter().map(File).collect())),
            Recorded::Rows(rows) => {
                Heard::Rows(Ok(rows.into_iter().map(|row| row.into_iter().map(Value::from).collect()).collect()))
            }
            Recorded::Committed(rows) => Heard::Committed(Ok(store_ports::Written::new(rows))),
            Recorded::All(each) => Heard::All(each),
        };
        Answered { took: Elapsed::default(), heard }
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
