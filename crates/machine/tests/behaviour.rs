use std::process::ExitCode;

use design_messages::{Overran, Overruns};
use machine::{Asked, Commit, Fetch, Refusal, Request, Stores, Unstored};
use test_failure::{Failed, Passed};
use timer_ports::Wall;
use transcript_ports::Body;

const START: &str = "2026-12-02T00:00:00Z";
const TASK: &str = "worker";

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
