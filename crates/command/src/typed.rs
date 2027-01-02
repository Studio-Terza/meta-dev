use grammar::shell::{Commands, Source, Word};

use crate::refusal::Refusal;
use crate::ruled::Ruled;
use crate::spelled::Program;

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
        match typed.input.command.commands() {
            Commands::Plain(read) => {
                read.iter().find_map(|words| Refusal::of(words)).map_or(Ruled::Allowed, Ruled::Refused)
            }
            Commands::Unreadable(unreadable) => Ruled::Refused(Refusal::Unreadable(unreadable)),
        }
    }
}

impl Refusal {
    fn of(words: &[Word]) -> Option<Refusal> {
        let (head, targets) = words.split_first()?;
        match head.read()? {
            Program::Deletes => {
                let listed = targets.iter().all(|word| word.literal().is_some());
                (!listed).then(|| Refusal::Unlisted(head.clone()))
            }
            Program::Runs => Some(Refusal::Unread(head.clone())),
        }
    }
}
