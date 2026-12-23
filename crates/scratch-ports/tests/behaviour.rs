use scratch_ports::Scratch;
use test_failure::{Failed, Passed};

#[test]
fn every_scratch_is_a_directory_of_its_own_inside_another() -> Result<Passed, Failed> {
    let [one, other] = [Scratch::made()?, Scratch::made()?].map(|scratch| scratch.root());
    Passed::equal(&(one == other, one.parent() == other.parent(), one.parent().is_some()), &(false, true, true))
}
