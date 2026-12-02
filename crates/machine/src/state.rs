use std::time::Duration;

use derive::Next;
use dispatch_ports::{Call, Complained, Printed, Ran};
use timer_ports::{Elapsed, Pause, Wall};

pub trait Request {
    type Answer;

    fn asked(&self, now: Wall) -> Asked;

    fn heard(answered: &Answered, now: Wall) -> Self::Answer;
}

pub trait State: Sized {
    type Asks: Request;
    type Next: Driven;

    fn asks(&self) -> Self::Asks;

    fn next(self, answer: <Self::Asks as Request>::Answer) -> Self::Next;
}

pub trait Driven: Sized {
    type Ended;

    fn driven(self, tape: Tape<'_>) -> Played<Self::Ended>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asked {
    Ran(Vec<Call>),
    Paused(Pause),
    Said(String),
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(from = "Recorded")]
pub struct Answered {
    took: Elapsed,
    ran: Vec<Option<Ran>>,
}

#[derive(Debug, serde::Deserialize)]
enum Recorded {
    Succeeded(String),
    Failed(String),
    Refused(String),
    Overdue,
    Unrun,
    Paused(u64),
    Said,
}

#[derive(Debug)]
pub struct Tape<'heard> {
    now: Wall,
    heard: &'heard [Answered],
    asked: Vec<Asked>,
}

#[derive(Debug)]
pub struct Played<E> {
    pub asked: Vec<Asked>,
    pub ended: Option<E>,
}

#[derive(Debug)]
pub struct Ended<O>(pub O);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Say(pub String);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fanned<R>(pub Vec<R>);

#[derive(Next, Debug)]
pub enum Step<S: Driven<Ended = O>, O> {
    Next(S),
    Ended(Ended<O>),
}

impl Answered {
    #[must_use]
    pub fn new(took: Elapsed, ran: Vec<Option<Ran>>) -> Answered {
        Answered { took, ran }
    }

    #[must_use]
    pub fn ran(&self) -> Option<&Ran> {
        self.ran.first().and_then(Option::as_ref)
    }

    #[must_use]
    pub fn took(&self) -> Elapsed {
        self.took
    }
}

impl Asked {
    #[must_use]
    pub fn calls(self) -> Vec<Call> {
        match self {
            Asked::Ran(calls) => calls,
            Asked::Paused(_) | Asked::Said(_) => Vec::new(),
        }
    }
}

impl<'heard> Tape<'heard> {
    #[must_use]
    pub fn new(start: Wall, heard: &'heard [Answered]) -> Tape<'heard> {
        Tape { now: start, heard, asked: Vec::new() }
    }

    #[must_use]
    pub fn now(&self) -> Wall {
        self.now
    }

    fn played<S: State>(self, state: S) -> Played<<S::Next as Driven>::Ended> {
        let Tape { now, heard, asked: before } = self;
        let asked = before.into_iter().chain([state.asks().asked(now)]).collect();
        match heard.split_first() {
            Some((first, rest)) => {
                let later = now.after(first.took);
                state.next(S::Asks::heard(first, later)).driven(Tape { now: later, heard: rest, asked })
            }
            None => Played { asked, ended: None },
        }
    }
}

impl<E> Played<E> {
    pub fn map<O>(self, mapping: impl FnOnce(E) -> O) -> Played<O> {
        Played { asked: self.asked, ended: self.ended.map(mapping) }
    }
}

impl<S: State> Driven for S {
    type Ended = <S::Next as Driven>::Ended;

    fn driven(self, tape: Tape<'_>) -> Played<Self::Ended> {
        tape.played(self)
    }
}

impl<O> Driven for Ended<O> {
    type Ended = O;

    fn driven(self, tape: Tape<'_>) -> Played<O> {
        Played { asked: tape.asked, ended: Some(self.0) }
    }
}

impl Request for Pause {
    type Answer = Wall;

    fn asked(&self, _: Wall) -> Asked {
        Asked::Paused(*self)
    }

    fn heard(_: &Answered, now: Wall) -> Wall {
        now
    }
}

impl Request for Say {
    type Answer = Wall;

    fn asked(&self, _: Wall) -> Asked {
        Asked::Said(self.0.clone())
    }

    fn heard(_: &Answered, now: Wall) -> Wall {
        now
    }
}

impl<R: Request> Request for Fanned<R> {
    type Answer = Vec<R::Answer>;

    fn asked(&self, now: Wall) -> Asked {
        Asked::Ran(self.0.iter().flat_map(|request| request.asked(now).calls()).collect())
    }

    fn heard(answered: &Answered, now: Wall) -> Vec<R::Answer> {
        let each = answered.ran.iter().map(|ran| Answered { took: answered.took, ran: vec![ran.clone()] });
        each.map(|single| R::heard(&single, now)).collect()
    }
}

impl From<Recorded> for Answered {
    fn from(recorded: Recorded) -> Answered {
        let ran = |ran: Option<Ran>| Answered { took: Elapsed::default(), ran: vec![ran] };
        match recorded {
            Recorded::Succeeded(printed) => ran(Some(Ran::Succeeded(Printed::new(printed)))),
            Recorded::Failed(printed) => ran(Some(Ran::Failed(Printed::new(printed), Complained::default()))),
            Recorded::Refused(complained) => ran(Some(Ran::Failed(Printed::default(), Complained::new(complained)))),
            Recorded::Overdue => ran(Some(Ran::Overdue)),
            Recorded::Unrun => ran(None),
            Recorded::Paused(seconds) => {
                Answered { took: Elapsed::from(Duration::from_secs(seconds)), ran: Vec::new() }
            }
            Recorded::Said => Answered { took: Elapsed::default(), ran: Vec::new() },
        }
    }
}
