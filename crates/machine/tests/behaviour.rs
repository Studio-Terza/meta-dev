use std::num::NonZeroU32;
use std::process::ExitCode;

use design_messages::{AgentId, Reported, Reporter, StreamSchema};
use gh_ports::PullNumber;
use machine::{Answered, Asked, Commit, Fetch, Refusal, Request, Stores, Unstored};
use port_core::Run;
use sqlite_ports::SqliteOpener;
use store_ports::{Opens, Written};
use test_failure::{Failed, Passed};
use timer_ports::Wall;

const START: &str = "2026-12-02T00:00:00Z";
const PULL: u32 = 776;
const AGENT: &str = "worker";

#[test]
fn a_committed_batch_lands_in_the_store_and_a_fetch_reads_it_back() -> Result<ExitCode, Failed> {
    let run = Run::root();
    let store = run.port(SqliteOpener.in_memory::<StreamSchema>());
    let at = Wall::read(START).ok_or("the start is not a time")?;
    let pull = PullNumber::new(NonZeroU32::new(PULL).ok_or("a pull is never zero")?);
    let agent = AgentId::try_new(AGENT.to_owned())?;
    let written = store.committed(Commit::of(Reported::new(pull, agent.clone())));
    let fetch = Fetch(Reporter::new(pull));
    let Asked::Fetched(statement) = fetch.asked(at) else { return Err("a fetch asks the store for rows".into()) };
    let heard = fetch.heard(&Answered::Rows(store.fetched(statement)), at);
    Passed::equal(&(written, heard), &(Ok(Written::new(1)), Ok(Some(agent))))
}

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
