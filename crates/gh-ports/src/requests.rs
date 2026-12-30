use std::marker::PhantomData;

use file_ports::Location;
use git_ports::Repository;
use json_ports::Decode;
use machine_derive::Request;

#[derive(Debug)]
struct Gh;

impl Gh {
    const PROGRAM: &'static str = "gh";
    const REPO: &'static str = "--repo";
    const QUICK: u32 = 60;
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words(
        "pr", "list", Gh::REPO, repository, "--state", "all", "--limit", "100", "--json",
        "number,state,title,headRefName,body",
    ),
    timeout = Gh::QUICK,
    answer = json(Vec<Listed>),
)]
pub struct PullList<Listed: Decode> {
    repository: Repository,
    directory: Location,
    listing: PhantomData<fn() -> Listed>,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words("run", "list", Gh::REPO, repository, "--limit", "200", "--json", "headBranch,workflowName,attempt"),
    timeout = Gh::QUICK,
    answer = json(Vec<Listed>),
)]
pub struct RecentRuns<Listed: Decode> {
    repository: Repository,
    directory: Location,
    listing: PhantomData<fn() -> Listed>,
}

impl<Listed: Decode> PullList<Listed> {
    #[must_use]
    pub fn new(repository: Repository, directory: Location) -> PullList<Listed> {
        PullList { repository, directory, listing: PhantomData }
    }
}

impl<Listed: Decode> RecentRuns<Listed> {
    #[must_use]
    pub fn new(repository: Repository, directory: Location) -> RecentRuns<Listed> {
        RecentRuns { repository, directory, listing: PhantomData }
    }
}
