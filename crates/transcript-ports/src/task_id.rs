use std::collections::BTreeSet;

use grammar::{Grammar, Unread, Whole};
use json_derive::Foreign;
use logos::Logos;
use newtype::Checked;
use newtype_derive::{Arbitrary, CheckedDeserialize, Display, Newtype};
use store_derive::Column;

use crate::blank::Blank;

#[derive(
    Newtype, Arbitrary, Column, Display, CheckedDeserialize, Foreign, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash,
)]
#[newtype(checked)]
pub struct TaskId(String);

#[derive(Foreign, Clone, Debug, PartialEq, Eq)]
pub struct TaskFile(Vec<TaskId>);

#[derive(Logos, Clone, Debug, PartialEq, Eq)]
enum Noticed {
    #[regex("<task-id>[^<]+</task-id>", |task| TaskId::within("<task-id>", task.slice(), "</task-id>"))]
    Task(TaskId),
    #[regex("[^<]+")]
    #[token("<")]
    Other,
}

#[derive(Logos, Clone, Debug, PartialEq, Eq)]
enum Stem {
    #[regex("agent-a[0-9a-f]{16}", |stem| TaskId::within("agent-", stem.slice(), "").map(|id| TaskFile(vec![id])))]
    #[regex("agent-a[a-z0-9-]+-[0-9a-f]{16}", |stem| {
        let name = TaskId::within("agent-a", stem.slice(), "-0123456789abcdef");
        TaskId::within("agent-", stem.slice(), "").zip(name).map(|(id, named)| TaskFile(vec![id, named]))
    })]
    #[regex("[^/]+", |stem| TaskId::within("", stem.slice(), "").map(|id| TaskFile(vec![id])))]
    File(TaskFile),
}

impl Checked for TaskId {
    type Error = Blank;

    fn checked(text: &String) -> Result<&String, Blank> {
        text.chars().next().map(|_first| text).ok_or(Blank)
    }
}

impl TaskId {
    fn within(before: &str, slice: &str, after: &str) -> Option<TaskId> {
        slice.get(before.len()..slice.len().saturating_sub(after.len())).map(|id| TaskId(id.to_owned()))
    }
}

impl Grammar for TaskId {
    type Unread = Unread;

    fn parsed(notice: &str) -> Result<TaskId, Unread> {
        let task = |noticed| match noticed {
            Noticed::Task(task) => Some(task),
            Noticed::Other => None,
        };
        Whole::known(notice).find_map(task).ok_or(Unread)
    }
}

impl Grammar for TaskFile {
    type Unread = Unread;

    fn parsed(stem: &str) -> Result<TaskFile, Unread> {
        Whole::exactly(stem).map(|[Stem::File(file)]| file).ok_or(Unread)
    }
}

impl TaskFile {
    #[must_use]
    pub fn stopped(self, tasks: &BTreeSet<TaskId>) -> Option<TaskFile> {
        self.0.iter().any(|id| tasks.contains(id)).then_some(self)
    }
}
