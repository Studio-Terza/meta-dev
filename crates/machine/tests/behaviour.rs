use std::num::NonZeroU32;
use std::process::ExitCode;

use design_messages::{AgentId, Reported, Reporter};
use gh_ports::PullNumber;
use machine::{Asked, Commit, Fetch, Refusal, Request, Stores, Unstored};
use test_failure::{Failed, Passed};
use timer_ports::Wall;

const START: &str = "2026-12-02T00:00:00Z";
const PULL: u32 = 776;
const AGENT: &str = "worker";

#[test]
fn without_a_store_every_fetch_and_commit_is_refused_as_unrecorded() -> Result<ExitCode, Failed> {
    let at = Wall::read(START).ok_or("the start is not a time")?;
    let pull = PullNumber::new(NonZeroU32::new(PULL).ok_or("a pull is never zero")?);
    let agent = AgentId::try_new(AGENT.to_owned())?;
    let Asked::Fetched(statement) = Fetch(Reporter::new(pull)).asked(at) else {
        return Err("a fetch asks the store for rows".into());
    };
    let refused = (Unstored.fetched(statement), Unstored.committed(Commit::of(Reported::new(pull, agent))));
    Passed::equal(&refused, &(Err(Refusal::Unrecorded), Err(Refusal::Unrecorded)))
}
