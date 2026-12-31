use cites::{Detail, DetailNumber, Project};
use file_ports::Location;
use gh_ports::{HeadName, PullNumber, Workflow};
use json_derive::Ours;
use newtype_derive::{Deserialize, Serialize};

use crate::message::MessageRef;

#[derive(Debug, serde::Deserialize, serde::Serialize, Ours)]
pub(crate) struct Queue {
    #[serde(default)]
    item: Vec<Item>,
}

#[derive(Debug, serde::Deserialize, serde::Serialize, Ours)]
#[serde(rename_all = "kebab-case")]
enum Item {
    Spec(Awaited),
    Pull(PullNumber),
    Escalation(Escalated),
    Ruling(Ruling),
}

#[derive(Debug, serde::Deserialize, serde::Serialize, Ours)]
struct Awaited {
    project: Project,
    detail: DetailNumber,
    #[serde(default)]
    landed: Vec<PullNumber>,
}

#[derive(Deserialize, Serialize, Debug)]
struct Segment(String);

#[derive(Debug, serde::Deserialize, serde::Serialize, Ours)]
struct Escalated {
    at: Option<Target>,
    cause: Cause,
    from: Location,
}

#[derive(Debug, serde::Deserialize, serde::Serialize, Ours)]
#[serde(rename_all = "kebab-case")]
enum Target {
    Pull(PullNumber),
    Branch(HeadName),
}

#[derive(Debug, serde::Deserialize, serde::Serialize, Ours)]
#[serde(rename_all = "kebab-case")]
enum Cause {
    Blocked,
    Blocker(Blocker),
    Repeated(Workflow),
    Rerun(Workflow),
    Cancelled(Workflow),
    Conflicting,
}

#[derive(Debug, serde::Deserialize, serde::Serialize, Ours)]
#[serde(rename_all = "kebab-case")]
enum Blocker {
    Design(Vec<Segment>),
    Question(Detail),
    Infrastructure,
}

#[derive(Debug, serde::Deserialize, serde::Serialize, Ours)]
struct Ruling {
    asked: MessageRef,
    ruled: Option<MessageRef>,
}
