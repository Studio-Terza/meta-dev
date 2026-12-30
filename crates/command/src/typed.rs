use grammar::shell::{Source, Unreadable};

use crate::commands::Commands;
use crate::refusal::Refusal;
use crate::ruled::Ruled;

#[derive(json_derive::Foreign, Debug, serde::Deserialize)]
pub struct Typed {
    #[serde(rename = "tool_input")]
    input: Input,
}

#[derive(Debug, serde::Deserialize)]
struct Input {
    command: Source,
}

impl From<Typed> for Ruled {
    fn from(typed: Typed) -> Ruled {
        match Commands::try_from(typed) {
            Ok(commands) => Ruled::from(commands),
            Err(unreadable) => Ruled::Refused(Refusal::Unreadable(unreadable)),
        }
    }
}

impl TryFrom<Typed> for Commands {
    type Error = Unreadable;

    fn try_from(typed: Typed) -> Result<Commands, Unreadable> {
        typed.input.command.commands().map(|commands| commands.into_iter().collect())
    }
}
