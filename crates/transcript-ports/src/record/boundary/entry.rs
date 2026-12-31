mod assistant;
mod attachment;
mod harnessed;
mod stamp;
mod user;
mod voice;

use json_ports::{Json, JsonFailure, Text};

use crate::Line;
use crate::step::Step;
use assistant::Assistant;
use attachment::Attached;
use user::User;

#[derive(Debug)]
pub(crate) enum Entry {
    User(User),
    Assistant(Assistant),
    Attachment(Attached),
    Passed,
}

#[derive(json_derive::Foreign, serde::Deserialize, Clone, Copy, Debug)]
struct Kinded {
    #[serde(rename = "type")]
    tag: Tag,
}

#[derive(serde::Deserialize, Clone, Copy, Debug)]
#[serde(rename_all = "kebab-case")]
enum Tag {
    User,
    Assistant,
    Attachment,
    #[serde(other)]
    Other,
}

impl Entry {
    pub fn read(line: &Text) -> Result<Entry, JsonFailure> {
        let Kinded { tag } = line.decoded::<Json, _>()?;
        match tag {
            Tag::User => User::read(line).map(Entry::User),
            Tag::Assistant => Assistant::read(line).map(Entry::Assistant),
            Tag::Attachment => Attached::read(line).map(Entry::Attachment),
            Tag::Other => Ok(Entry::Passed),
        }
    }

    pub fn steps(&self) -> Vec<Step> {
        match self {
            Entry::User(user) => user.step().into_iter().collect(),
            Entry::Assistant(assistant) => assistant.steps(),
            Entry::Attachment(_) | Entry::Passed => Vec::new(),
        }
    }
}

impl From<Entry> for Option<Line> {
    fn from(entry: Entry) -> Option<Line> {
        match entry {
            Entry::User(user) => user.line(),
            Entry::Assistant(assistant) => assistant.line(),
            Entry::Attachment(attached) => attached.line(),
            Entry::Passed => None,
        }
    }
}
