use json_ports::{Json, JsonFailure, Text};

use super::stamp::Stamp;
use super::user::Wording;
use super::voice::Source;
use crate::Line;

#[derive(json_derive::Foreign, Debug, serde::Deserialize)]
struct Attaching {
    attachment: Carried,
}

#[derive(Debug, serde::Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Carried {
    QueuedCommand {
        prompt: Wording,
        origin: Option<Source>,
    },
    #[serde(other)]
    Other,
}

#[derive(Debug)]
pub(crate) struct Attached {
    stamp: Stamp,
    carried: Carried,
}

impl Attached {
    pub fn read(line: &Text) -> Result<Attached, JsonFailure> {
        let Attaching { attachment } = line.decoded::<Json, _>()?;
        Ok(Attached { stamp: line.decoded::<Json, _>()?, carried: attachment })
    }

    pub fn line(self) -> Option<Line> {
        match self.carried {
            Carried::QueuedCommand { prompt, origin } => prompt.heard(origin, self.stamp),
            Carried::Other => None,
        }
    }
}
