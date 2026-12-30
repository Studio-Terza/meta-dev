use std::marker::PhantomData;
use std::num::NonZeroU64;

use file_ports::Location;
use git_ports::{Branch, CommitSha, Diff, Repository};
use json_ports::Decode;
use machine_derive::Request;

use crate::answers::{Attempted, Check, Compared, Found, PullBody};
use crate::names::{PullNumber, RunId, Tried};

#[derive(Debug)]
struct Gh;

impl Gh {
    const PROGRAM: &'static str = "gh";
    const BASE: &'static str = "main";
    const MUTANTS: &'static str = "mutants.yml";
    const REPO: &'static str = "--repo";
    const REMOTE: &'static str = "query($url:URI!,$ref:String!){repository:resource(url:$url)\
                                  {... on Repository{ref(qualifiedName:$ref){target{oid}}}}}";
    const QUICK: u32 = 60;
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words("pr", "view", pull, Gh::REPO, repository, "--json", "headRefName,headRefOid"),
    timeout = Gh::QUICK,
    answer = json(Viewed),
)]
pub struct PullHead<Viewed: Decode> {
    pull: PullNumber,
    repository: Repository,
    directory: Location,
    viewing: PhantomData<fn() -> Viewed>,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words("pr", "view", pull, Gh::REPO, repository, "--json", "headRefOid,body,files"),
    timeout = Gh::QUICK,
    answer = json(Viewed),
)]
pub struct PullFiles<Viewed: Decode> {
    pull: PullNumber,
    repository: Repository,
    directory: Location,
    viewing: PhantomData<fn() -> Viewed>,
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
    words(
        "api", "graphql", "-f", format!("url=https://github.com/{repository}"),
        "-f", format!("ref=refs/heads/{}", Gh::BASE), "-f", format!("query={}", Gh::REMOTE),
    ),
    timeout = Gh::QUICK,
    answer = json(Found),
)]
pub struct MainHead {
    repository: Repository,
    directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words(
        "pr", "list", Gh::REPO, repository, "--state", "open", "--base", Gh::BASE, "--limit", "100", "--json",
        "number,headRefOid,headRefName,mergeable,body",
    ),
    timeout = Gh::QUICK,
    answer = json(Vec<Listed>),
)]
pub struct OpenPulls<Listed: Decode> {
    repository: Repository,
    directory: Location,
    listing: PhantomData<fn() -> Listed>,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words(
        "pr", "list", Gh::REPO, repository, "--state", "closed", "--base", Gh::BASE, "--limit", "100", "--json",
        "number,headRefName,headRefOid,mergedAt",
    ),
    timeout = Gh::QUICK,
    answer = json(Vec<Listed>),
)]
pub struct ClosedPulls<Listed: Decode> {
    repository: Repository,
    directory: Location,
    listing: PhantomData<fn() -> Listed>,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words(
        "run", "list", Gh::REPO, repository, "--limit", "200", "--json",
        "databaseId,headBranch,headSha,workflowName,attempt,status,conclusion,updatedAt",
    ),
    timeout = Gh::QUICK,
    answer = json(Vec<Listed>),
)]
pub struct RecentRuns<Listed: Decode> {
    repository: Repository,
    directory: Location,
    listing: PhantomData<fn() -> Listed>,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = Gh::PROGRAM, words("run", "cancel", run, Gh::REPO, repository), timeout = Gh::QUICK, answer = ran)]
pub struct RunCancel {
    run: RunId,
    repository: Repository,
    directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words("pr", "merge", pull, Gh::REPO, repository, "--merge", "--match-head-commit", head),
    timeout = Gh::QUICK,
    answer = ran,
)]
pub struct PullMerge {
    pull: PullNumber,
    head: CommitSha,
    repository: Repository,
    directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words("pr", "update-branch", pull, Gh::REPO, repository),
    timeout = Gh::QUICK,
    answer = ran,
)]
pub struct BranchUpdate {
    pull: PullNumber,
    repository: Repository,
    directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = Gh::PROGRAM, words("pr", "diff", pull, Gh::REPO, repository), timeout = Gh::QUICK, answer = heard(Diff))]
pub struct PullDiff {
    pull: PullNumber,
    repository: Repository,
    directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words("pr", "view", branch, Gh::REPO, repository, "--json", "number,headRefOid,body"),
    timeout = Gh::QUICK,
    answer = json(Viewed),
)]
pub struct CheckedOutPull<Viewed: Decode> {
    branch: Branch,
    repository: Repository,
    directory: Location,
    viewing: PhantomData<fn() -> Viewed>,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words("pr", "edit", pull, Gh::REPO, repository, "--body", body),
    timeout = Gh::QUICK,
    answer = ran,
)]
pub struct BodyEdit {
    pull: PullNumber,
    body: PullBody,
    repository: Repository,
    directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = Gh::PROGRAM, timeout = Gh::QUICK, answer = json(Compared))]
pub enum Compare {
    #[request(words("api", format!("repos/{repository}/compare/{}...{head}", Gh::BASE)))]
    Ahead { head: CommitSha, repository: Repository, directory: Location },
    #[request(words("api", format!("repos/{repository}/compare/{head}...{}", Gh::BASE)))]
    Behind { head: CommitSha, repository: Repository, directory: Location },
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words("pr", "checks", pull, Gh::REPO, repository, "--json", "name,bucket,link"),
    timeout = Gh::QUICK,
    answer = json(Vec<Check>),
    failed,
)]
pub struct ChecksList {
    pull: PullNumber,
    repository: Repository,
    directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words("run", "list", Gh::REPO, repository, "--commit", commit, "--json", "databaseId,attempt"),
    timeout = Gh::QUICK,
    answer = json(Vec<Run>),
)]
pub struct RunList {
    commit: CommitSha,
    repository: Repository,
    directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words("workflow", "run", Gh::MUTANTS, Gh::REPO, repository, "--ref", branch, "-f", format!("pull={pull}")),
    timeout = Gh::QUICK,
    answer = ran,
)]
pub struct MutantsDispatch {
    branch: Branch,
    pull: PullNumber,
    repository: Repository,
    directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words("run", "view", run, Gh::REPO, repository, "--attempt", number, "--json", "jobs"),
    timeout = Gh::QUICK,
    answer = json(Attempted),
)]
pub struct RunAttempt {
    run: NonZeroU64,
    number: Tried,
    repository: Repository,
    directory: Location,
}

#[derive(json_derive::Foreign, Debug, serde::Deserialize)]
pub struct Run {
    #[serde(rename = "databaseId")]
    id: NonZeroU64,
    attempt: Tried,
}

impl<Viewed: Decode> PullHead<Viewed> {
    #[must_use]
    pub fn new(pull: PullNumber, repository: Repository, directory: Location) -> PullHead<Viewed> {
        PullHead { pull, repository, directory, viewing: PhantomData }
    }
}

impl<Viewed: Decode> PullFiles<Viewed> {
    #[must_use]
    pub fn new(pull: PullNumber, repository: Repository, directory: Location) -> PullFiles<Viewed> {
        PullFiles { pull, repository, directory, viewing: PhantomData }
    }
}

impl<Listed: Decode> PullList<Listed> {
    #[must_use]
    pub fn new(repository: Repository, directory: Location) -> PullList<Listed> {
        PullList { repository, directory, listing: PhantomData }
    }
}

impl MainHead {
    #[must_use]
    pub fn new(repository: Repository, directory: Location) -> MainHead {
        MainHead { repository, directory }
    }
}

impl<Listed: Decode> OpenPulls<Listed> {
    #[must_use]
    pub fn new(repository: Repository, directory: Location) -> OpenPulls<Listed> {
        OpenPulls { repository, directory, listing: PhantomData }
    }
}

impl<Listed: Decode> ClosedPulls<Listed> {
    #[must_use]
    pub fn new(repository: Repository, directory: Location) -> ClosedPulls<Listed> {
        ClosedPulls { repository, directory, listing: PhantomData }
    }
}

impl<Listed: Decode> RecentRuns<Listed> {
    #[must_use]
    pub fn new(repository: Repository, directory: Location) -> RecentRuns<Listed> {
        RecentRuns { repository, directory, listing: PhantomData }
    }
}

impl RunCancel {
    #[must_use]
    pub fn new(run: RunId, repository: Repository, directory: Location) -> RunCancel {
        RunCancel { run, repository, directory }
    }
}

impl PullMerge {
    #[must_use]
    pub fn new(pull: PullNumber, head: CommitSha, repository: Repository, directory: Location) -> PullMerge {
        PullMerge { pull, head, repository, directory }
    }
}

impl BranchUpdate {
    #[must_use]
    pub fn new(pull: PullNumber, repository: Repository, directory: Location) -> BranchUpdate {
        BranchUpdate { pull, repository, directory }
    }
}

impl PullDiff {
    #[must_use]
    pub fn new(pull: PullNumber, repository: Repository, directory: Location) -> PullDiff {
        PullDiff { pull, repository, directory }
    }
}

impl<Viewed: Decode> CheckedOutPull<Viewed> {
    #[must_use]
    pub fn new(branch: Branch, repository: Repository, directory: Location) -> CheckedOutPull<Viewed> {
        CheckedOutPull { branch, repository, directory, viewing: PhantomData }
    }
}

impl BodyEdit {
    #[must_use]
    pub fn new(pull: PullNumber, body: PullBody, repository: Repository, directory: Location) -> BodyEdit {
        BodyEdit { pull, body, repository, directory }
    }
}

impl ChecksList {
    #[must_use]
    pub fn new(pull: PullNumber, repository: Repository, directory: Location) -> ChecksList {
        ChecksList { pull, repository, directory }
    }
}

impl RunList {
    #[must_use]
    pub fn new(commit: CommitSha, repository: Repository, directory: Location) -> RunList {
        RunList { commit, repository, directory }
    }
}

impl MutantsDispatch {
    #[must_use]
    pub fn new(branch: Branch, pull: PullNumber, repository: Repository, directory: Location) -> MutantsDispatch {
        MutantsDispatch { branch, pull, repository, directory }
    }
}

impl Run {
    pub fn earlier<'run>(
        &'run self,
        repository: &'run Repository,
        directory: &'run Location,
    ) -> impl Iterator<Item = RunAttempt> + use<'run> {
        self.attempt.earlier().map(|number| RunAttempt {
            run: self.id,
            number,
            repository: repository.clone(),
            directory: directory.clone(),
        })
    }
}
