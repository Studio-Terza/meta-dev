use port_core::{Op, OpName, Pass, Protocol, Real, Release, ReleaseReceipt, Released, Resource, Run, Serve};
use port_derive::{Ask, Op, Protocol, Real, Resource};

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("the session lock was already gone")]
struct Gone;

#[derive(Op, Ask, Debug)]
#[ask(Answer = SessionLock)]
struct Locking(Option<Gone>);

#[derive(Resource, Debug)]
struct SessionLock(Option<Gone>);

#[derive(Protocol, Real, Debug)]
#[protocol(name = "session-list")]
struct Memory;

impl Release for SessionLock {
    type Failure = Gone;

    fn release(&mut self, pass: Pass<'_, Released<SessionLock>>) -> Result<ReleaseReceipt, Gone> {
        self.0.map_or_else(|| Ok(pass.released()), Err)
    }
}

impl Serve<Locking> for Memory {
    fn served(&self, _pass: Pass<'_, Locking>, Locking(gone): Locking) -> SessionLock {
        SessionLock(gone)
    }
}

impl Memory {
    fn real<Adapted: Protocol + Real>(adapter: Adapted) -> Adapted {
        adapter
    }
}

#[test]
fn a_derived_op_names_itself_by_the_module_and_type_that_declare_it() {
    assert_eq!(OpName::of::<Locking>().to_string(), "behaviour::Locking");
    assert_eq!(SessionLock::NAME, "behaviour::SessionLock");
    assert_eq!(SessionLock::RELEASE, "behaviour::SessionLock::release");
    assert_eq!(Released::<SessionLock>::NAME, "behaviour::SessionLock::release");
}

#[test]
fn a_real_port_answers_an_ask_with_the_resource_it_names_which_is_released_through_its_hold() {
    let run = Run::root();
    let port = run.port(Memory::real(Memory));
    let ended = [None, Some(Gone)].map(|gone| match port.acquire(Locking(gone)).end() {
        Ok(_receipt) => String::from("released"),
        Err(unreleased) => unreleased.to_string(),
    });
    assert_eq!(ended, [String::from("released"), Gone.to_string()]);
}
