use std::marker::PhantomData;
use std::num::NonZeroU32;
use std::path::PathBuf;

use design_messages::{CommitSha, PullNumber};
use dispatch_ports::{Call, Command, Ran};
use git_ports::Branch;
use grammar::lines::Lines;
use json_ports::Decode;
use port_core::Request;
use timer_ports::Deadline;

use crate::gh::{Gh, Unread};

pub trait Viewed: Decode {
    const FIELDS: &'static str;
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[answer(Result<Fields, Unread>)]
pub struct PullView<Fields> {
    viewing: Viewing,
    fields: PhantomData<Fields>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Viewing {
    Numbered(PullNumber),
    Branched(Branch),
}

#[derive(Debug, serde::Deserialize)]
pub struct Head {
    #[serde(rename = "headRefOid")]
    head: CommitSha,
}

#[derive(Debug, serde::Deserialize)]
pub struct Merging {
    mergeable: Mergeability,
    #[serde(rename = "mergeStateStatus")]
    state: MergeState,
}

#[derive(serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
enum Mergeability {
    #[serde(rename = "MERGEABLE")]
    Clean,
    #[serde(rename = "CONFLICTING")]
    Conflicting,
    #[serde(rename = "UNKNOWN")]
    Unknown,
}

#[derive(serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
enum MergeState {
    Behind,
    Dirty,
    #[serde(other)]
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Merge {
    Current,
    Stale,
}

#[derive(Debug, serde::Deserialize)]
pub struct Landed {
    state: PullState,
    #[serde(rename = "headRefName")]
    branch: Branch,
    #[serde(rename = "headRefOid")]
    head: CommitSha,
}

#[derive(serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum PullState {
    #[serde(rename = "MERGED")]
    Merged,
    #[serde(rename = "OPEN")]
    Open,
    #[serde(rename = "CLOSED")]
    Closed,
}

#[derive(Debug, serde::Deserialize)]
pub struct Opened {
    number: NonZeroU32,
}

#[derive(Request, Clone, Copy, Debug, PartialEq, Eq)]
#[answer(Result<Vec<Listed>, Unread>)]
pub struct PullList;

#[derive(Debug, serde::Deserialize)]
pub struct Listed {
    number: PullNumber,
    state: PullState,
    title: String,
    #[serde(rename = "headRefName")]
    branch: String,
    body: String,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[answer(Option<Ran>)]
pub struct PullCreate {
    branch: Branch,
    title: String,
    body: String,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[answer(Result<Option<CommitSha>, Unread>)]
pub struct RemoteHead {
    branch: Branch,
}

#[derive(Debug, serde::Deserialize)]
struct Found {
    data: Data,
}

#[derive(Debug, serde::Deserialize)]
struct Data {
    repository: Holder,
}

#[derive(Debug, serde::Deserialize)]
struct Holder {
    #[serde(rename = "ref")]
    reference: Option<Targeted>,
}

#[derive(Debug, serde::Deserialize)]
struct Targeted {
    target: Oid,
}

#[derive(Debug, serde::Deserialize)]
struct Oid {
    oid: CommitSha,
}

#[derive(Request, Clone, Copy, Debug, PartialEq, Eq)]
#[answer(Result<Compared, Unread>)]
pub enum Compare {
    Ahead(CommitSha),
    Behind(CommitSha),
}

#[derive(Debug, serde::Deserialize)]
pub struct Compared {
    commits: Vec<Committed>,
}

#[derive(Debug, serde::Deserialize)]
struct Committed {
    commit: Message,
}

#[derive(Debug, serde::Deserialize)]
struct Message {
    message: String,
}

impl<Fields> PullView<Fields> {
    #[must_use]
    pub fn numbered(pull: PullNumber) -> PullView<Fields> {
        PullView { viewing: Viewing::Numbered(pull), fields: PhantomData }
    }

    #[must_use]
    pub fn branched(branch: Branch) -> PullView<Fields> {
        PullView { viewing: Viewing::Branched(branch), fields: PhantomData }
    }
}

impl<Fields: Viewed> Command for PullView<Fields> {
    fn call(&self, directory: PathBuf, deadline: Deadline) -> Call {
        let viewed = match &self.viewing {
            Viewing::Numbered(pull) => pull.to_string(),
            Viewing::Branched(branch) => branch.to_string(),
        };
        Gh::call(&["pr", "view", &viewed, "--json", Fields::FIELDS], directory, deadline)
    }

    fn answer(ran: Option<&Ran>) -> Result<Fields, Unread> {
        Gh::decoded(ran.and_then(Ran::succeeded))
    }
}

impl Viewed for Head {
    const FIELDS: &'static str = "headRefOid";
}

impl Head {
    #[must_use]
    pub fn head(&self) -> CommitSha {
        self.head
    }
}

impl Viewed for Merging {
    const FIELDS: &'static str = "mergeable,mergeStateStatus";
}

impl Merging {
    #[must_use]
    pub fn merge(&self) -> Merge {
        match (self.mergeable, self.state) {
            (Mergeability::Conflicting, MergeState::Behind | MergeState::Dirty | MergeState::Other)
            | (Mergeability::Clean | Mergeability::Unknown, MergeState::Behind | MergeState::Dirty) => Merge::Stale,
            (Mergeability::Clean | Mergeability::Unknown, MergeState::Other) => Merge::Current,
        }
    }
}

impl Viewed for Landed {
    const FIELDS: &'static str = "state,headRefName,headRefOid";
}

impl Landed {
    #[must_use]
    pub fn state(&self) -> PullState {
        self.state
    }

    #[must_use]
    pub fn branch(&self) -> &Branch {
        &self.branch
    }

    #[must_use]
    pub fn head(&self) -> CommitSha {
        self.head
    }
}

impl Viewed for Opened {
    const FIELDS: &'static str = "number";
}

impl Opened {
    #[must_use]
    pub fn pull(&self) -> PullNumber {
        PullNumber::new(self.number)
    }
}

impl PullList {
    const LIMIT: &'static str = "100";
    const FIELDS: &'static str = "number,state,title,headRefName,body";
}

impl Command for PullList {
    fn call(&self, directory: PathBuf, deadline: Deadline) -> Call {
        let listed = ["pr", "list", "--state", "all", "--limit", PullList::LIMIT, "--json", PullList::FIELDS];
        Gh::call(&listed, directory, deadline)
    }

    fn answer(ran: Option<&Ran>) -> Result<Vec<Listed>, Unread> {
        Gh::decoded(ran.and_then(Ran::succeeded))
    }
}

impl Listed {
    #[must_use]
    pub fn number(&self) -> PullNumber {
        self.number
    }

    #[must_use]
    pub fn state(&self) -> PullState {
        self.state
    }

    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    #[must_use]
    pub fn headed(&self, branch: &str) -> Option<&Listed> {
        (self.branch == branch).then_some(self)
    }

    #[must_use]
    pub fn summary(&self) -> Option<String> {
        Lines::from(self.body.as_str()).into_iter().next()
    }
}

impl PullCreate {
    #[must_use]
    pub fn new(branch: Branch, title: String, body: String) -> PullCreate {
        PullCreate { branch, title, body }
    }
}

impl Command for PullCreate {
    fn call(&self, directory: PathBuf, deadline: Deadline) -> Call {
        let branch = self.branch.to_string();
        let created =
            ["pr", "create", "--head", &branch, "--base", Gh::BASE, "--title", &self.title, "--body", &self.body];
        Gh::call(&created, directory, deadline)
    }

    fn answer(ran: Option<&Ran>) -> Option<Ran> {
        ran.cloned()
    }
}

impl RemoteHead {
    const OWNER: &'static str = "owner={owner}";
    const NAME: &'static str = "name={repo}";
    const QUERY: &'static str = "query($owner:String!,$name:String!,$ref:String!){repository(owner:$owner,name:$name)\
                                 {ref(qualifiedName:$ref){target{oid}}}}";

    #[must_use]
    pub fn new(branch: Branch) -> RemoteHead {
        RemoteHead { branch }
    }
}

impl Command for RemoteHead {
    fn call(&self, directory: PathBuf, deadline: Deadline) -> Call {
        let reference = format!("ref=refs/heads/{}", self.branch);
        let query = format!("query={}", RemoteHead::QUERY);
        let asked =
            [Gh::API, "graphql", "-F", RemoteHead::OWNER, "-F", RemoteHead::NAME, "-f", &reference, "-f", &query];
        Gh::call(&asked, directory, deadline)
    }

    fn answer(ran: Option<&Ran>) -> Result<Option<CommitSha>, Unread> {
        let found: Found = Gh::decoded(ran.and_then(Ran::succeeded))?;
        Ok(found.data.repository.reference.map(|targeted| targeted.target.oid))
    }
}

impl Command for Compare {
    fn call(&self, directory: PathBuf, deadline: Deadline) -> Call {
        let compared = match self {
            Compare::Ahead(head) => format!("{}/compare/{}...{head}", Gh::REPOSITORY, Gh::BASE),
            Compare::Behind(head) => format!("{}/compare/{head}...{}", Gh::REPOSITORY, Gh::BASE),
        };
        Gh::call(&[Gh::API, &compared], directory, deadline)
    }

    fn answer(ran: Option<&Ran>) -> Result<Compared, Unread> {
        Gh::decoded(ran.and_then(Ran::succeeded))
    }
}

impl Compared {
    #[must_use]
    pub fn messages(self) -> Vec<String> {
        self.commits.into_iter().map(|committed| committed.commit.message).collect()
    }
}
