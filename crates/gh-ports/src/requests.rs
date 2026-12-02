use std::num::NonZeroU64;
use std::path::{Path, PathBuf};

use design_messages::{CommitSha, PullNumber};
use git_ports::Branch;
use machine::Request;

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
    pub directory: PathBuf,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words("pr", "view", pull, "--json", "mergeable,mergeStateStatus"),
    timeout = Gh::QUICK,
    answer = json(Merging),
)]
pub struct PullMerging {
    pub pull: PullNumber,
    pub directory: PathBuf,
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
    pub directory: PathBuf,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = Gh::PROGRAM, words("pr", "view", branch, "--json", "number"), timeout = Gh::QUICK, answer = json(Opened))]
pub struct BranchPull {
    pub branch: Branch,
    pub directory: PathBuf,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words("pr", "list", "--state", "all", "--limit", "100", "--json", "number,state,title,headRefName,body"),
    timeout = Gh::QUICK,
    answer = json(Vec<Listed>),
)]
pub struct PullList {
    pub directory: PathBuf,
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
    pub directory: PathBuf,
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
    pub directory: PathBuf,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words("pr", "list", "--state", "open", "--base", Gh::BASE, "--limit", "100", "--json", "number,headRefOid"),
    timeout = Gh::QUICK,
    answer = json(Vec<Open>),
)]
pub struct OpenPulls {
    pub directory: PathBuf,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = Gh::PROGRAM, words("pr", "update-branch", pull), timeout = Gh::QUICK, answer = ran)]
pub struct BranchUpdate {
    pub pull: PullNumber,
    pub directory: PathBuf,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words("pr", "view", "--json", "number,headRefOid,body"),
    timeout = Gh::QUICK,
    answer = json(Described),
)]
pub struct CheckedOutPull {
    pub directory: PathBuf,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = Gh::PROGRAM, words("pr", "edit", pull, "--body", body), timeout = Gh::QUICK, answer = ran)]
pub struct BodyEdit {
    pub pull: PullNumber,
    pub body: String,
    pub directory: PathBuf,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = Gh::PROGRAM, timeout = Gh::QUICK, answer = json(Compared))]
pub enum Compare {
    #[request(words("api", format!("{}/compare/{}...{head}", Gh::REPOSITORY, Gh::BASE)))]
    Ahead { head: CommitSha, directory: PathBuf },
    #[request(words("api", format!("{}/compare/{head}...{}", Gh::REPOSITORY, Gh::BASE)))]
    Behind { head: CommitSha, directory: PathBuf },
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
    pub directory: PathBuf,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = Gh::PROGRAM, words("pr", "checks", pull, "--watch", "--fail-fast"), timeout = Gh::WATCH, answer = ran)]
pub struct ChecksWatch {
    pub pull: PullNumber,
    pub directory: PathBuf,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = Gh::PROGRAM, timeout = Gh::QUICK, answer = ran)]
pub enum LabelEdit {
    #[request(words("pr", "edit", pull, "--add-label", label))]
    Added { pull: PullNumber, label: String, directory: PathBuf },
    #[request(words("pr", "edit", pull, "--remove-label", label))]
    Removed { pull: PullNumber, label: String, directory: PathBuf },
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
    pub directory: PathBuf,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Gh::PROGRAM,
    words("run", "list", "--workflow", Gh::MUTANTS, "--branch", branch, "--json", "databaseId,headSha,status"),
    timeout = Gh::QUICK,
    answer = json(Vec<Running>),
)]
pub struct MutantsRuns {
    pub branch: Branch,
    pub directory: PathBuf,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = Gh::PROGRAM, words("run", "cancel", run), timeout = Gh::QUICK, answer = ran)]
pub struct RunCancel {
    run: NonZeroU64,
    directory: PathBuf,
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
    directory: PathBuf,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = Gh::PROGRAM, words("run", "view", "--job", job, "--log-failed"), timeout = Gh::QUICK, answer = ran)]
pub struct JobLog {
    pub job: JobId,
    pub directory: PathBuf,
}

impl Running {
    #[must_use]
    pub fn superseded(&self, head: CommitSha, directory: &Path) -> Option<RunCancel> {
        let cancel = RunCancel { run: self.id(), directory: directory.to_path_buf() };
        self.live().filter(|held| *held != head).map(|_held| cancel)
    }
}

impl Run {
    pub fn earlier<'run>(&'run self, directory: &'run Path) -> impl Iterator<Item = RunAttempt> + use<'run> {
        (1..self.attempt().get()).map(|number| RunAttempt {
            run: self.id(),
            number,
            directory: directory.to_path_buf(),
        })
    }
}
