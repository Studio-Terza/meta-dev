use port_core::{Ask, Op, Protocol, Real, Resource};
use port_derive::{Ask, Op, Protocol, Real, Resource};

#[derive(Op, Ask, Debug)]
#[ask(Answer = SessionLock)]
struct Locking;

#[derive(Resource, Debug)]
struct SessionLock;

#[derive(Protocol, Real, Debug)]
struct Memory;

impl Memory {
    fn answered<Adapted: Protocol + Real, Asked: Ask>(_: &Adapted, _: &Asked, answer: Asked::Answer) -> Asked::Answer {
        answer
    }
}

#[test]
fn an_op_and_the_resource_it_is_answered_with_are_named_by_the_module_and_type_that_declare_them() {
    let SessionLock = Memory::answered(&Memory, &Locking, SessionLock);
    let named = ["Locking", "SessionLock", "SessionLock::release"].map(|name| format!("behaviour::{name}"));
    assert_eq!([Locking::NAME, SessionLock::NAME, SessionLock::RELEASE], named);
}
