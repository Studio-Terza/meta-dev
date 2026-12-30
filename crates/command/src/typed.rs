use grammar::shell::{Source, Unreadable};
use machine::Edge;

use crate::commands::Commands;
use crate::refusal::Refusal;
use crate::ruled::Ruled;
use crate::scratch::Scratch;

#[derive(json_derive::Foreign, Debug, serde::Deserialize)]
pub struct Typed {
    #[serde(rename = "tool_input")]
    input: Input,
}

#[derive(Debug, serde::Deserialize)]
struct Input {
    command: Source,
}

impl Edge<&Scratch> for Typed {
    type Next = Ruled;

    fn take(self, scratch: &Scratch) -> Ruled {
        match Commands::try_from(self) {
            Ok(commands) => commands.take(scratch),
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
