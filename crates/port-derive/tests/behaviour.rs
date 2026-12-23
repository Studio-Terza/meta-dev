use std::sync::Mutex;

use invariants::Unpoisoned;
use newtype::Wrapping;
use newtype_derive::Newtype;
use port_core::{Ask, Held, Op, OpName, Pass, Protocol, Real, Release, ReleaseReceipt, Released, Resource, Run, Serve};
use port_derive::{Ask, Op, Protocol, Real, Resource};

#[derive(Newtype, Clone, Debug, PartialEq, Eq)]
struct Session(String);

#[derive(Newtype, Clone, Copy, Debug, PartialEq, Eq)]
struct Tally(usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("the session lock was already gone")]
struct Gone;

#[derive(Op, Ask, Debug)]
#[ask(Answer = Vec<Session>)]
struct Sessions;

#[derive(Op, Ask, Debug)]
#[ask(Answer = Tally)]
struct Counted(Session);

#[derive(Op, Ask, Debug)]
#[ask(Answer = SessionLock)]
struct Locking(Session);

#[derive(Op, Ask, Debug)]
#[ask(Answer = Asked::Answer)]
struct Relayed<Asked: Ask>(Asked);

#[derive(Resource, Debug)]
struct SessionLock {
    held: Session,
}

#[derive(Protocol, Clone, Debug, PartialEq, Eq)]
#[protocol(name = "session-list")]
struct Listing(Vec<Session>);

#[derive(Real, Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Sessioned;

#[derive(Debug, Default)]
struct Memory {
    sessions: Mutex<Vec<Session>>,
}

#[derive(Debug)]
struct Spoken;

#[derive(Debug, PartialEq, Eq)]
struct Rendered<Written>(Written);

#[derive(Debug, PartialEq, Eq)]
struct Adapted<Adapter>(Adapter);

impl Release for SessionLock {
    type Failure = Gone;

    fn release(&mut self, pass: Pass<'_, Released<SessionLock>>) -> Result<ReleaseReceipt, Gone> {
        let held = !self.held.clone().taken().is_empty();
        held.then_some(pass).map(Pass::released).ok_or(Gone)
    }
}

impl Serve<Sessions> for Memory {
    fn served(&self, _pass: Pass<'_, Sessions>, _: Sessions) -> Vec<Session> {
        self.sessions.lock().unpoisoned().clone()
    }
}

impl Serve<Counted> for Memory {
    fn served(&self, _pass: Pass<'_, Counted>, Counted(session): Counted) -> Tally {
        Tally::new(session.taken().len())
    }
}

impl Serve<Locking> for Memory {
    fn served(&self, _pass: Pass<'_, Locking>, Locking(session): Locking) -> SessionLock {
        SessionLock { held: session }
    }
}

impl Spoken {
    fn answer<Asking: Ask>() -> OpName {
        Asking::NAME
    }
}

impl<Written: Protocol> From<Written> for Rendered<Written> {
    fn from(written: Written) -> Rendered<Written> {
        Rendered(written)
    }
}

impl<Adapter: Real> From<Adapter> for Adapted<Adapter> {
    fn from(adapter: Adapter) -> Adapted<Adapter> {
        Adapted(adapter)
    }
}

#[test]
fn a_derived_op_names_itself_by_the_module_and_type_that_declare_it() {
    assert_eq!(Spoken::answer::<Sessions>(), OpName::new("behaviour::Sessions"));
    assert_eq!(Spoken::answer::<Counted>(), OpName::new("behaviour::Counted"));
    assert_eq!(Spoken::answer::<Relayed<Sessions>>(), Spoken::answer::<Sessions>());
    assert_eq!(SessionLock::NAME, OpName::new("behaviour::SessionLock"));
    assert_eq!(SessionLock::RELEASE, OpName::new("behaviour::SessionLock::release"));
    assert_eq!(Released::<SessionLock>::NAME, OpName::new("behaviour::SessionLock::release"));
}

#[test]
fn a_derived_ask_answers_a_port_with_the_type_it_names() {
    let run = Run::root();
    let port = run.port(Memory { sessions: Mutex::new(vec![Session::new(String::from("a"))]) });
    let listed = port.ask(Sessions);
    let counted = port.ask(Counted(Session::new(String::from("said"))));
    assert_eq!(listed, vec![Session::new(String::from("a"))]);
    assert_eq!(counted, Tally::new(4));
}

#[test]
fn a_derived_resource_is_released_once_through_the_hold_that_took_it() {
    let run = Run::root();
    let port = run.port(Memory::default());
    let held: Held<'_, SessionLock> = port.acquire(Locking(Session::new(String::from("a"))));
    let gone: Held<'_, SessionLock> = port.acquire(Locking(Session::new(String::new())));
    assert!(held.end().is_ok());
    assert_eq!(gone.end().map_err(|unreleased| unreleased.to_string()), Err(Gone.to_string()));
}

#[test]
fn a_derived_protocol_renders_a_text_format_and_a_derived_real_marks_a_real_adapter() {
    let listing = Listing(vec![Session::new(String::from("a"))]);
    assert_eq!(Rendered::from(listing.clone()), Rendered(listing));
    assert_eq!(Adapted::from(Sessioned), Adapted(Sessioned));
}
