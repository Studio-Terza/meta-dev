use std::collections::BTreeSet;
use std::str::FromStr;

use grammar::{Unread, Whole};
use json_derive::Foreign;
use logos::Logos;
use newtype_derive::{Arbitrary, Display, Parsed, Serialize};
use store_derive::Column;

use crate::Body;
use crate::blank::Blank;

#[derive(Parsed, Arbitrary, Column, Display, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[newtype(checked)]
pub struct TaskId(String);

#[derive(Foreign, Clone, Debug, PartialEq, Eq)]
pub struct TaskFile(Vec<TaskId>);

#[derive(Logos, json_derive::Foreign, Clone, Debug, PartialEq, Eq)]
enum Noticed {
    #[regex("<task-id>[^<]+</task-id>", |task| TaskId::within("<task-id>", task.slice(), "</task-id>"))]
    Task(TaskId),
    #[regex("[^<]+")]
    #[token("<")]
    Other,
}

#[derive(Logos, json_derive::Foreign, Clone, Debug, PartialEq, Eq)]
enum Stem {
    #[regex("agent-a[0-9a-f]{16}", |stem| TaskId::within("agent-", stem.slice(), "").map(|id| TaskFile(vec![id])))]
    #[regex("agent-a[a-z0-9-]+-[0-9a-f]{16}", |stem| {
        let name = TaskId::within("agent-a", stem.slice(), "-0123456789abcdef");
        TaskId::within("agent-", stem.slice(), "").zip(name).map(|(id, named)| TaskFile(vec![id, named]))
    })]
    #[regex("[^/]+", |stem| TaskId::within("", stem.slice(), "").map(|id| TaskFile(vec![id])))]
    File(TaskFile),
}

impl FromStr for TaskId {
    type Err = Blank;

    fn from_str(text: &str) -> Result<TaskId, Blank> {
        text.chars().next().map(|_first| TaskId(text.to_owned())).ok_or(Blank)
    }
}

impl TaskId {
    fn within(before: &str, slice: &str, after: &str) -> Option<TaskId> {
        slice.get(before.len()..slice.len().saturating_sub(after.len())).map(|id| TaskId(id.to_owned()))
    }
}

impl Body {
    #[must_use]
    pub fn noticed(&self) -> Option<TaskId> {
        Whole::known(&self.to_string()).into_iter().find_map(|noticed| match noticed {
            Noticed::Task(task) => Some(task),
            Noticed::Other => None,
        })
    }
}

impl FromStr for TaskFile {
    type Err = Unread;

    fn from_str(stem: &str) -> Result<TaskFile, Unread> {
        Whole::of(stem).map(|Stem::File(file)| file).ok_or(Unread)
    }
}

impl TaskFile {
    #[must_use]
    pub fn stopped(self, tasks: &BTreeSet<TaskId>) -> Option<TaskFile> {
        self.0.iter().any(|id| tasks.contains(id)).then_some(self)
    }
}
