use json_ports::{Json, JsonFailure, Text};

use super::stamp::Stamp;
use super::voice::Source;
use crate::{Body, Line};

#[derive(Debug, serde::Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Heard {
    Text {
        text: Body,
    },
    #[serde(other)]
    Other,
}

#[derive(Debug, serde::Deserialize)]
#[serde(untagged)]
pub enum Wording {
    Typed(Body),
    Blocks(Vec<Heard>),
}

#[derive(json_derive::Foreign, Debug, serde::Deserialize)]
struct Spoke {
    origin: Option<Source>,
    message: Voiced,
}

#[derive(Debug, serde::Deserialize)]
struct Voiced {
    content: Wording,
}

#[derive(Debug)]
pub(crate) struct User {
    stamp: Stamp,
    origin: Option<Source>,
    content: Wording,
}

impl User {
    pub fn read(line: &Text) -> Result<User, JsonFailure> {
        let spoke = line.decoded::<Json, Spoke>()?;
        Ok(User { stamp: line.decoded::<Json, _>()?, origin: spoke.origin, content: spoke.message.content })
    }

    pub fn line(self) -> Option<Line> {
        self.content.heard(self.origin, self.stamp)
    }
}

impl Wording {
    pub fn heard(self, origin: Option<Source>, stamp: Stamp) -> Option<Line> {
        let texts = |blocks: Vec<Heard>| {
            Body::whole(blocks.into_iter().filter_map(|block| match block {
                Heard::Text { text } => Some(text),
                Heard::Other => None,
            }))
        };
        match self {
            Wording::Typed(text) => Source::heard(origin, stamp, text),
            Wording::Blocks(blocks) => Source::heard(origin, stamp, texts(blocks)?),
        }
    }
}
