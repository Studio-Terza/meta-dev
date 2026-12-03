use std::process::ExitCode;

use design_messages::{Overran, Overruns, StreamSchema};
use machine::{Answered, Asked, Commit, Fetch, Refusal, Request, Stores, Unstored};
use port_core::Run;
use sqlite_ports::SqliteOpener;
use store_ports::{Opens, Written};
use test_failure::{Failed, Passed};
use timer_ports::Wall;
use transcript_ports::Body;

const START: &str = "2026-12-02T00:00:00Z";
const TASK: &str = "worker";

#[test]
fn a_committed_batch_lands_in_the_store_and_a_fetch_reads_it_back() -> Result<ExitCode, Failed> {
    let run = Run::root();
    let store = run.port(SqliteOpener.in_memory::<StreamSchema>());
    let at = Wall::read(START).ok_or("the start is not a time")?;
    let task = Body::try_new(TASK.to_owned())?;
    let written = store.committed(Commit::of(Overran::from(vec![task.clone()])));
    let fetch = Fetch(Overruns);
    let Asked::Fetched(statement) = fetch.asked(at) else { return Err("a fetch asks the store for rows".into()) };
    let heard = fetch.heard(&Answered::Rows(store.fetched(statement)), at);
    Passed::equal(&(written, heard), &(Ok(Written::new(1)), Ok(vec![task])))
}

#[test]
fn without_a_store_every_fetch_and_commit_is_refused_as_unrecorded() -> Result<ExitCode, Failed> {
    let at = Wall::read(START).ok_or("the start is not a time")?;
    let task = Body::try_new(TASK.to_owned())?;
    let Asked::Fetched(statement) = Fetch(Overruns).asked(at) else {
        return Err("a fetch asks the store for rows".into());
    };
    let refused = (Unstored.fetched(statement), Unstored.committed(Commit::of(Overran::from(vec![task]))));
    Passed::equal(&refused, &(Err(Refusal::Unrecorded), Err(Refusal::Unrecorded)))
}
