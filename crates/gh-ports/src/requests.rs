use std::num::NonZeroU64;

use design_messages::{CommitSha, PullNumber};
use git_ports::Branch;
use port_core::Request;

use crate::answers::{
    Attempted, Check, Compared, Described, Found, Head, JobId, Landed, Listed, Merging, Open, Opened, Run, Running,
};

#[derive(Debug)]
struct Gh;

impl Gh {
    const PROGRAM: &'static str = "gh";
    const BASE: &'static str = "main";
    const MUTANTS: &'static str = "mutants.yml";
    const REPOSITORY: &'static str = "repos/{owner}/{repo}";
    const REMOTE: &'static str = "query($owner:String!,$name:String!,$ref:String!){repository(owner:$owner,name:$name)\
                                  {ref(qualifiedName:$ref){target{oid}}}}";
}

#[derive(Request, Clone, Copy, Debug, PartialEq, Eq)]
#[request(program = Gh::PROGRAM, words("pr", "view", pull, "--json", "headRefName,headRefOid"), answer = json(Head))]
pub struct PullHead {
    pub pull: PullNumber,
}

#[derive(Request, Clone, Copy, Debug, PartialEq, Eq)]
#[request(program = Gh::PROGRAM, words("pr", "view", pull, "--json", "mergeable,mergeStateStatus"), answer = json(Merging))]
pub struct PullMerging {
    pub pull: PullNumber,
}

#[derive(Request, Clone, Copy, Debug, PartialEq, Eq)]
#[request(program = Gh::PROGRAM, words("pr", "view", pull, "--json", "state,headRefName,headRefOid"), answer = json(Landed))]
pub struct PullLanded {
    pub pull: PullNumber,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = Gh::PROGRAM, words("pr", "view", branch, "--json", "number"), answer = json(Opened))]
pub struct BranchPull {
    pub branch: Branch,
}

#[derive(Request, Clone, Copy, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words("pr", "list", "--state", "all", "--limit", "100", "--json", "number,state,title,headRefName,body"),
    answer = json(Vec<Listed>),
)]
pub struct PullList;

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words("pr", "create", "--head", branch, "--base", Gh::BASE, "--title", title, "--body", body),
    answer = ran,
)]
pub struct PullCreate {
    pub branch: Branch,
    pub title: String,
    pub body: String,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words(
        "api", "graphql", "-F", "owner={owner}", "-F", "name={repo}",
        "-f", format!("ref=refs/heads/{branch}"), "-f", format!("query={}", Gh::REMOTE),
    ),
    answer = json(Found),
)]
pub struct RemoteHead {
    pub branch: Branch,
}

#[derive(Request, Clone, Copy, Debug, PartialEq, Eq)]
#[request(program = Gh::PROGRAM, answer = json(Compared))]
pub enum Compare {
    #[request(words("api", format!("{}/compare/{}...{head}", Gh::REPOSITORY, Gh::BASE)))]
    Ahead { head: CommitSha },
    #[request(words("api", format!("{}/compare/{head}...{}", Gh::REPOSITORY, Gh::BASE)))]
    Behind { head: CommitSha },
}

#[derive(Request, Clone, Copy, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words("pr", "list", "--state", "open", "--base", Gh::BASE, "--limit", "100", "--json", "number,headRefOid"),
    answer = json(Vec<Open>),
)]
pub struct OpenPulls;

#[derive(Request, Clone, Copy, Debug, PartialEq, Eq)]
#[request(program = Gh::PROGRAM, words("pr", "update-branch", pull), answer = ran)]
pub struct BranchUpdate {
    pub pull: PullNumber,
}

#[derive(Request, Clone, Copy, Debug, PartialEq, Eq)]
#[request(program = Gh::PROGRAM, words("pr", "view", "--json", "number,headRefOid,body"), answer = json(Described))]
pub struct CheckedOutPull;

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = Gh::PROGRAM, words("pr", "edit", pull, "--body", body), answer = ran)]
pub struct BodyEdit {
    pub pull: PullNumber,
    pub body: String,
}

#[derive(Request, Clone, Copy, Debug, PartialEq, Eq)]
#[request(program = Gh::PROGRAM, words("pr", "checks", pull, "--json", "name,bucket,link"), answer = json(Vec<Check>), failed)]
pub struct ChecksList {
    pub pull: PullNumber,
}

#[derive(Request, Clone, Copy, Debug, PartialEq, Eq)]
#[request(program = Gh::PROGRAM, words("pr", "checks", pull, "--watch", "--fail-fast"), answer = ran)]
pub struct ChecksWatch {
    pub pull: PullNumber,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = Gh::PROGRAM, answer = ran)]
pub enum LabelEdit {
    #[request(words("pr", "edit", pull, "--add-label", label))]
    Added { pull: PullNumber, label: String },
    #[request(words("pr", "edit", pull, "--remove-label", label))]
    Removed { pull: PullNumber, label: String },
}

#[derive(Request, Clone, Copy, Debug, PartialEq, Eq)]
#[request(program = Gh::PROGRAM, words("run", "list", "--commit", commit, "--json", "databaseId,attempt"), answer = json(Vec<Run>))]
pub struct RunList {
    pub commit: CommitSha,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words("run", "list", "--workflow", Gh::MUTANTS, "--branch", branch, "--json", "databaseId,headSha,status"),
    answer = json(Vec<Running>),
)]
pub struct MutantsRuns {
    pub branch: Branch,
}

#[derive(Request, Clone, Copy, Debug, PartialEq, Eq)]
#[request(program = Gh::PROGRAM, words("run", "cancel", run), answer = ran)]
pub struct RunCancel {
    run: NonZeroU64,
}

#[derive(Request, Clone, Copy, Debug, PartialEq, Eq)]
#[request(program = Gh::PROGRAM, words("run", "view", run, "--attempt", number, "--json", "jobs"), answer = json(Attempted))]
pub struct RunAttempt {
    run: NonZeroU64,
    number: u32,
}

#[derive(Request, Clone, Copy, Debug, PartialEq, Eq)]
#[request(program = Gh::PROGRAM, words("run", "view", "--job", job, "--log-failed"), answer = ran)]
pub struct JobLog {
    pub job: JobId,
}

impl Running {
    #[must_use]
    pub fn superseded(&self, head: CommitSha) -> Option<RunCancel> {
        self.live().filter(|held| *held != head).map(|_held| RunCancel { run: self.id() })
    }
}

impl Run {
    pub fn earlier(&self) -> impl Iterator<Item = RunAttempt> + use<'_> {
        (1..self.attempt().get()).map(|number| RunAttempt { run: self.id(), number })
    }
}
