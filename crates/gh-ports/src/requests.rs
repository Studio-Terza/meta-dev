use std::num::NonZeroU64;

use file_ports::Location;
use git_ports::Branch;
use machine::Request;

use crate::answers::{
    Attempted, Check, Compared, Described, Found, Head, JobId, Landed, Listed, Merged, Open, Opened, Run, Workflowed,
};
use crate::names::{CommitSha, PullNumber, RunId};

#[derive(Debug)]
struct Gh;

impl Gh {
    const PROGRAM: &'static str = "gh";
    const BASE: &'static str = "main";
    const MUTANTS: &'static str = "mutants.yml";
    const REPOSITORY: &'static str = "repos/{owner}/{repo}";
    const REMOTE: &'static str = "query($owner:String!,$name:String!,$ref:String!){repository(owner:$owner,name:$name)\
                                  {ref(qualifiedName:$ref){target{oid}}}}";
    const QUICK: u32 = 60;
    const WATCH: u32 = 20 * 60;
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words("pr", "view", pull, "--json", "headRefName,headRefOid"),
    timeout = Gh::QUICK,
    answer = json(Head),
)]
pub struct PullHead {
    pub pull: PullNumber,
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words("pr", "view", pull, "--json", "state,headRefName,headRefOid"),
    timeout = Gh::QUICK,
    answer = json(Landed),
)]
pub struct PullLanded {
    pub pull: PullNumber,
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = Gh::PROGRAM, words("pr", "view", branch, "--json", "number"), timeout = Gh::QUICK, answer = json(Opened))]
pub struct BranchPull {
    pub branch: Branch,
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words("pr", "list", "--state", "all", "--limit", "100", "--json", "number,state,title,headRefName,body"),
    timeout = Gh::QUICK,
    answer = json(Vec<Listed>),
)]
pub struct PullList {
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words("pr", "create", "--head", branch, "--base", Gh::BASE, "--title", title, "--body", body),
    timeout = Gh::QUICK,
    answer = ran,
)]
pub struct PullCreate {
    pub branch: Branch,
    pub title: String,
    pub body: String,
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words(
        "api", "graphql", "-F", "owner={owner}", "-F", "name={repo}",
        "-f", format!("ref=refs/heads/{branch}"), "-f", format!("query={}", Gh::REMOTE),
    ),
    timeout = Gh::QUICK,
    answer = json(Found),
)]
pub struct RemoteHead {
    pub branch: Branch,
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words(
        "api", "graphql", "-F", "owner={owner}", "-F", "name={repo}",
        "-f", format!("ref=refs/heads/{}", Gh::BASE), "-f", format!("query={}", Gh::REMOTE),
    ),
    timeout = Gh::QUICK,
    answer = json(Found),
)]
pub struct MainHead {
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words(
        "pr", "list", "--state", "open", "--base", Gh::BASE, "--limit", "100", "--json",
        "number,headRefOid,headRefName,mergeable,body",
    ),
    timeout = Gh::QUICK,
    answer = json(Vec<Open>),
)]
pub struct OpenPulls {
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words("pr", "list", "--state", "merged", "--base", Gh::BASE, "--limit", "100", "--json", "number,headRefName,headRefOid"),
    timeout = Gh::QUICK,
    answer = json(Vec<Merged>),
)]
pub struct MergedPulls {
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words(
        "run", "list", "--limit", "200", "--json",
        "databaseId,headBranch,headSha,workflowName,attempt,status,conclusion",
    ),
    timeout = Gh::QUICK,
    answer = json(Vec<Workflowed>),
)]
pub struct RecentRuns {
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = Gh::PROGRAM, words("run", "cancel", run), timeout = Gh::QUICK, answer = ran)]
pub struct RunCancel {
    pub run: RunId,
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words("pr", "merge", pull, "--merge", "--match-head-commit", head),
    timeout = Gh::QUICK,
    answer = ran,
)]
pub struct PullMerge {
    pub pull: PullNumber,
    pub head: CommitSha,
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = Gh::PROGRAM, words("pr", "update-branch", pull), timeout = Gh::QUICK, answer = ran)]
pub struct BranchUpdate {
    pub pull: PullNumber,
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words("pr", "view", "--json", "number,headRefOid,body"),
    timeout = Gh::QUICK,
    answer = json(Described),
)]
pub struct CheckedOutPull {
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = Gh::PROGRAM, words("pr", "edit", pull, "--body", body), timeout = Gh::QUICK, answer = ran)]
pub struct BodyEdit {
    pub pull: PullNumber,
    pub body: String,
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = Gh::PROGRAM, timeout = Gh::QUICK, answer = json(Compared))]
pub enum Compare {
    #[request(words("api", format!("{}/compare/{}...{head}", Gh::REPOSITORY, Gh::BASE)))]
    Ahead { head: CommitSha, directory: Location },
    #[request(words("api", format!("{}/compare/{head}...{}", Gh::REPOSITORY, Gh::BASE)))]
    Behind { head: CommitSha, directory: Location },
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words("pr", "checks", pull, "--json", "name,bucket,link"),
    timeout = Gh::QUICK,
    answer = json(Vec<Check>),
    failed,
)]
pub struct ChecksList {
    pub pull: PullNumber,
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = Gh::PROGRAM, words("pr", "checks", pull, "--watch", "--fail-fast"), timeout = Gh::WATCH, answer = ran)]
pub struct ChecksWatch {
    pub pull: PullNumber,
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words("run", "list", "--commit", commit, "--json", "databaseId,attempt"),
    timeout = Gh::QUICK,
    answer = json(Vec<Run>),
)]
pub struct RunList {
    pub commit: CommitSha,
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words("workflow", "run", Gh::MUTANTS, "--ref", branch, "-f", format!("pull={pull}")),
    timeout = Gh::QUICK,
    answer = ran,
)]
pub struct MutantsDispatch {
    pub branch: Branch,
    pub pull: PullNumber,
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words("run", "view", run, "--attempt", number, "--json", "jobs"),
    timeout = Gh::QUICK,
    answer = json(Attempted),
)]
pub struct RunAttempt {
    run: NonZeroU64,
    number: u32,
    directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = Gh::PROGRAM, words("run", "view", "--job", job, "--log-failed"), timeout = Gh::QUICK, answer = ran)]
pub struct JobLog {
    pub job: JobId,
    pub directory: Location,
}

impl Run {
    pub fn earlier<'run>(&'run self, directory: &'run Location) -> impl Iterator<Item = RunAttempt> + use<'run> {
        (1..self.attempt().get()).map(|number| RunAttempt { run: self.id(), number, directory: directory.clone() })
    }
}
