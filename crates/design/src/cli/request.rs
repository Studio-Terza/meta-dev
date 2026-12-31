mod command;
mod ground;
pub(crate) mod ignored;
mod local;
mod words;

use console_ports::{Argument, Environment, Heard, Shown, Variables};
use file_ports::Location;
use logos::Logos;
use machine::Answerer;

use super::failure::Failure;
use command::Command;
pub use ground::{Ground, Kept};
pub use local::{Local, Locals};
pub use words::Encoded;

#[derive(Debug)]
pub struct Request {
    command: Command,
    workspace: Option<Location>,
    harness: Option<Location>,
}

#[derive(Debug)]
struct Words {
    spoken: Vec<Argument>,
    flagged: Option<Location>,
}

#[derive(Logos, json_derive::Foreign, Clone, Copy, Debug, PartialEq, Eq)]
enum Flag {
    #[token("--workspace")]
    Workspace,
    #[token("--harness")]
    Harness,
}

impl Request {
    pub fn parsed(arguments: &[Argument]) -> Result<Request, Failure> {
        let workspace = Words::heard(arguments, Flag::Workspace)?;
        let harness = Words::heard(&workspace.spoken, Flag::Harness)?;
        let command = Command::spoken(&harness.spoken)?;
        Ok(Request { command, workspace: workspace.flagged, harness: harness.flagged })
    }

    pub fn ground(&self, variables: Variables) -> Result<Ground, Failure> {
        Ground::new(variables, self.workspace.as_ref(), self.harness.as_ref())
    }

    pub fn heard(&self, environment: &impl Environment) -> Result<Option<Heard>, Failure> {
        self.command.heard(environment)
    }

    pub fn told(self, heard: Option<&Heard>, ground: &Ground, answers: &impl Answerer) -> Result<Shown, Failure> {
        self.command.told(heard, ground, answers)
    }
}

impl Words {
    fn heard(given: &[Argument], flag: Flag) -> Result<Words, Failure> {
        let found = given.iter().position(|word| word.word() == Some(flag));
        found.map_or(Ok(Words { spoken: given.to_vec(), flagged: None }), |at| {
            let (before, after) = given.split_at(at);
            match after {
                [_flag, path, rest @ ..] => Ok(Words {
                    spoken: before.iter().chain(rest).cloned().collect(),
                    flagged: Some(Location::from(path)),
                }),
                [] | [_] => Err(Failure::Usage),
            }
        })
    }
}
