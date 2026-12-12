use std::num::NonZeroU64;

use file_ports::Location;
use git_ports::{Branch, CommitSha};
use machine_derive::Request;

use crate::answers::{
    Attempted, Check, Closed, Compared, Described, Diff, Found, Head, JobId, Listed, Open, Opened, Run, Viewed,
    Workflowed,
};
use crate::names::{PullNumber, Repository, RunId};

#[derive(Debug)]
struct Gh;

impl Gh {
    const PROGRAM: &'static str = "gh";
    const BASE: &'static str = "main";
    const MUTANTS: &'static str = "mutants.yml";
    const REPO: &'static str = "--repo";
    const REMOTE: &'static str = "query($owner:String!,$name:String!,$ref:String!){repository(owner:$owner,name:$name)\
                                  {ref(qualifiedName:$ref){target{oid}}}}";
    const QUICK: u32 = 60;
    const WATCH: u32 = 20 * 60;
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words("pr", "view", pull, Gh::REPO, repository, "--json", "headRefName,headRefOid"),
    timeout = Gh::QUICK,
    answer = json(Head),
)]
pub struct PullHead {
    pub pull: PullNumber,
    pub repository: Repository,
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words("pr", "view", pull, Gh::REPO, repository, "--json", "headRefOid,body,files"),
    timeout = Gh::QUICK,
    answer = json(Viewed),
)]
pub struct PullFiles {
    pub pull: PullNumber,
    pub repository: Repository,
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words("pr", "view", branch, Gh::REPO, repository, "--json", "number"),
    timeout = Gh::QUICK,
    answer = json(Opened),
)]
pub struct BranchPull {
    pub branch: Branch,
    pub repository: Repository,
    pub directory: Location,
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
pub struct PullList {
    pub repository: Repository,
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words(
        "pr", "create", Gh::REPO, repository, "--head", branch, "--base", Gh::BASE, "--title", title, "--body", body,
    ),
    timeout = Gh::QUICK,
    answer = ran,
)]
pub struct PullCreate {
    pub branch: Branch,
    pub title: String,
    pub body: String,
    pub repository: Repository,
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words(
        "api", "graphql", "-F", format!("owner={}", repository.owner()), "-F", format!("name={}", repository.name()),
        "-f", format!("ref=refs/heads/{branch}"), "-f", format!("query={}", Gh::REMOTE),
    ),
    timeout = Gh::QUICK,
    answer = json(Found),
)]
pub struct RemoteHead {
    pub branch: Branch,
    pub repository: Repository,
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words(
        "api", "graphql", "-F", format!("owner={}", repository.owner()), "-F", format!("name={}", repository.name()),
        "-f", format!("ref=refs/heads/{}", Gh::BASE), "-f", format!("query={}", Gh::REMOTE),
    ),
    timeout = Gh::QUICK,
    answer = json(Found),
)]
pub struct MainHead {
    pub repository: Repository,
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words(
        "pr", "list", Gh::REPO, repository, "--state", "open", "--base", Gh::BASE, "--limit", "100", "--json",
        "number,headRefOid,headRefName,mergeable,body",
    ),
    timeout = Gh::QUICK,
    answer = json(Vec<Open>),
)]
pub struct OpenPulls {
    pub repository: Repository,
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words(
        "pr", "list", Gh::REPO, repository, "--state", "closed", "--base", Gh::BASE, "--limit", "100", "--json",
        "number,headRefName,headRefOid,mergedAt",
    ),
    timeout = Gh::QUICK,
    answer = json(Vec<Closed>),
)]
pub struct ClosedPulls {
    pub repository: Repository,
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words(
        "run", "list", Gh::REPO, repository, "--limit", "200", "--json",
        "databaseId,headBranch,headSha,workflowName,attempt,status,conclusion,updatedAt",
    ),
    timeout = Gh::QUICK,
    answer = json(Vec<Workflowed>),
)]
pub struct RecentRuns {
    pub repository: Repository,
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = Gh::PROGRAM, words("run", "cancel", run, Gh::REPO, repository), timeout = Gh::QUICK, answer = ran)]
pub struct RunCancel {
    pub run: RunId,
    pub repository: Repository,
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words("pr", "merge", pull, Gh::REPO, repository, "--merge", "--match-head-commit", head),
    timeout = Gh::QUICK,
    answer = ran,
)]
pub struct PullMerge {
    pub pull: PullNumber,
    pub head: CommitSha,
    pub repository: Repository,
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words("pr", "update-branch", pull, Gh::REPO, repository),
    timeout = Gh::QUICK,
    answer = ran,
)]
pub struct BranchUpdate {
    pub pull: PullNumber,
    pub repository: Repository,
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = Gh::PROGRAM, words("pr", "diff", pull, Gh::REPO, repository), timeout = Gh::QUICK, answer = heard(Diff))]
pub struct PullDiff {
    pub pull: PullNumber,
    pub repository: Repository,
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words("pr", "view", branch, Gh::REPO, repository, "--json", "number,headRefOid,body"),
    timeout = Gh::QUICK,
    answer = json(Described),
)]
pub struct CheckedOutPull {
    pub branch: Branch,
    pub repository: Repository,
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words("pr", "edit", pull, Gh::REPO, repository, "--body", body),
    timeout = Gh::QUICK,
    answer = ran,
)]
pub struct BodyEdit {
    pub pull: PullNumber,
    pub body: String,
    pub repository: Repository,
    pub directory: Location,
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
    pub pull: PullNumber,
    pub repository: Repository,
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words("pr", "checks", pull, Gh::REPO, repository, "--watch", "--fail-fast"),
    timeout = Gh::WATCH,
    answer = ran,
)]
pub struct ChecksWatch {
    pub pull: PullNumber,
    pub repository: Repository,
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words("run", "list", Gh::REPO, repository, "--commit", commit, "--json", "databaseId,attempt"),
    timeout = Gh::QUICK,
    answer = json(Vec<Run>),
)]
pub struct RunList {
    pub commit: CommitSha,
    pub repository: Repository,
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words("workflow", "run", Gh::MUTANTS, Gh::REPO, repository, "--ref", branch, "-f", format!("pull={pull}")),
    timeout = Gh::QUICK,
    answer = ran,
)]
pub struct MutantsDispatch {
    pub branch: Branch,
    pub pull: PullNumber,
    pub repository: Repository,
    pub directory: Location,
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
    number: u32,
    repository: Repository,
    directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words("run", "view", "--job", job, Gh::REPO, repository, "--log-failed"),
    timeout = Gh::QUICK,
    answer = ran,
)]
pub struct JobLog {
    pub job: JobId,
    pub repository: Repository,
    pub directory: Location,
}

impl Run {
    pub fn earlier<'run>(
        &'run self,
        repository: &'run Repository,
        directory: &'run Location,
    ) -> impl Iterator<Item = RunAttempt> + use<'run> {
        (1..self.attempt().get()).map(|number| RunAttempt {
            run: self.id(),
            number,
            repository: repository.clone(),
            directory: directory.clone(),
        })
    }
}
