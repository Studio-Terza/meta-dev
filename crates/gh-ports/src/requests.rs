use file_ports::Location;
use git_ports::{Branch, CommitSha};
use grammar::git::Hunks;
use machine_derive::Request;
use number_ports::Ordinal;

use crate::answers::{
    Attempted, Check, Closed, Compared, Described, Found, Head, Listed, Open, Opened, PullBody, Run, Viewed, Workflowed,
};
use crate::names::{PullNumber, Repository, RunId};

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = "gh",
    words("pr", "view", pull, "--repo", repository, "--json", "headRefName,headRefOid"),
    timeout = 60,
    answer = json(Head),
)]
pub struct PullHead {
    pub pull: PullNumber,
    pub repository: Repository,
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = "gh",
    words("pr", "view", pull, "--repo", repository, "--json", "headRefOid,body,files"),
    timeout = 60,
    answer = json(Viewed),
)]
pub struct PullFiles {
    pub pull: PullNumber,
    pub repository: Repository,
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = "gh",
    words("pr", "view", branch, "--repo", repository, "--json", "number"),
    timeout = 60,
    answer = json(Opened),
)]
pub struct BranchPull {
    pub branch: Branch,
    pub repository: Repository,
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = "gh",
    words(
        "pr", "list", "--repo", repository, "--state", "all", "--limit", "100", "--json",
        "number,state,title,headRefName,body",
    ),
    timeout = 60,
    answer = json(Vec<Listed>),
)]
pub struct PullList {
    pub repository: Repository,
    pub directory: Location,
}

#[derive(derive_more::Display, Clone, Debug, PartialEq, Eq)]
pub enum Reference {
    #[display("refs/heads/main")]
    Main,
    #[display("refs/heads/{_0}")]
    Topic(Branch),
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = "gh",
    words(
        "api", "graphql",
        "-F", repository.made(|owner, _name| format!("owner={owner}")),
        "-F", repository.made(|_owner, name| format!("name={name}")),
        "-f", format!("ref={reference}"),
        "-f", "query=query($owner:String!,$name:String!,$ref:String!){repository(owner:$owner,name:$name){ref(qualifiedName:$ref){target{oid}}}}",
    ),
    timeout = 60,
    answer = json(Found),
)]
pub struct RemoteHead {
    pub reference: Reference,
    pub repository: Repository,
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = "gh",
    words(
        "pr", "list", "--repo", repository, "--state", "open", "--base", "main", "--limit", "100", "--json",
        "number,headRefOid,headRefName,mergeable,body",
    ),
    timeout = 60,
    answer = json(Vec<Open>),
)]
pub struct OpenPulls {
    pub repository: Repository,
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = "gh",
    words(
        "pr", "list", "--repo", repository, "--state", "closed", "--base", "main", "--limit", "100", "--json",
        "number,headRefName,headRefOid,mergedAt",
    ),
    timeout = 60,
    answer = json(Vec<Closed>),
)]
pub struct ClosedPulls {
    pub repository: Repository,
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = "gh",
    words(
        "run", "list", "--repo", repository, "--limit", "200", "--json",
        "databaseId,headBranch,headSha,workflowName,attempt,status,conclusion,updatedAt",
    ),
    timeout = 60,
    answer = json(Vec<Workflowed>),
)]
pub struct RecentRuns {
    pub repository: Repository,
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = "gh", words("run", "cancel", run, "--repo", repository), timeout = 60, answer = ran)]
pub struct RunCancel {
    pub run: RunId,
    pub repository: Repository,
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = "gh",
    words("pr", "merge", pull, "--repo", repository, "--merge", "--match-head-commit", head),
    timeout = 60,
    answer = ran,
)]
pub struct PullMerge {
    pub pull: PullNumber,
    pub head: CommitSha,
    pub repository: Repository,
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = "gh", words("pr", "update-branch", pull, "--repo", repository), timeout = 60, answer = ran)]
pub struct BranchUpdate {
    pub pull: PullNumber,
    pub repository: Repository,
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = "gh", words("pr", "diff", pull, "--repo", repository), timeout = 60, answer = heard(Hunks))]
pub struct PullDiff {
    pub pull: PullNumber,
    pub repository: Repository,
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = "gh",
    words("pr", "view", branch, "--repo", repository, "--json", "number,headRefOid,body"),
    timeout = 60,
    answer = json(Described),
)]
pub struct CheckedOutPull {
    pub branch: Branch,
    pub repository: Repository,
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = "gh", words("pr", "edit", pull, "--repo", repository, "--body", body), timeout = 60, answer = ran)]
pub struct BodyEdit {
    pub pull: PullNumber,
    pub body: PullBody,
    pub repository: Repository,
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = "gh", timeout = 60, answer = json(Compared))]
pub enum Compare {
    #[request(words("api", format!("repos/{repository}/compare/main...{head}")))]
    Ahead { head: CommitSha, repository: Repository, directory: Location },
    #[request(words("api", format!("repos/{repository}/compare/{head}...main")))]
    Behind { head: CommitSha, repository: Repository, directory: Location },
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = "gh",
    words("pr", "checks", pull, "--repo", repository, "--json", "name,bucket,link"),
    timeout = 60,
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
    program = "gh",
    words("pr", "checks", pull, "--repo", repository, "--watch", "--fail-fast"),
    timeout = 1200,
    answer = ran,
)]
pub struct ChecksWatch {
    pub pull: PullNumber,
    pub repository: Repository,
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = "gh",
    words("run", "list", "--repo", repository, "--commit", commit, "--json", "databaseId,attempt"),
    timeout = 60,
    answer = json(Vec<Run>),
)]
pub struct RunList {
    pub commit: CommitSha,
    pub repository: Repository,
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = "gh",
    words("workflow", "run", "mutants.yml", "--repo", repository, "--ref", branch, "-f", format!("pull={pull}")),
    timeout = 60,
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
    program = "gh",
    words("run", "view", run, "--repo", repository, "--attempt", number, "--json", "jobs"),
    timeout = 60,
    answer = json(Attempted),
)]
pub struct RunAttempt {
    run: RunId,
    number: Ordinal,
    repository: Repository,
    directory: Location,
}

impl Run {
    pub fn earlier<'run>(
        &'run self,
        repository: &'run Repository,
        directory: &'run Location,
    ) -> impl Iterator<Item = RunAttempt> + use<'run> {
        self.made(|run, attempt| {
            attempt.earlier().map(move |number| RunAttempt {
                run,
                number,
                repository: repository.clone(),
                directory: directory.clone(),
            })
        })
    }
}
