mod command;
mod ground;
mod ignored;
mod local;
mod persistence;
mod place;
mod projects;
mod queue;
mod typed;
mod words;

use console_ports::{Argument, Variables};
use store_ports::Opens;

use super::failure::Failure;
use command::Command;
pub use command::{Answer, Asked, Crew, Tape};
pub use ground::Ground;
pub use local::Local;
pub use place::{Given, Place};
use projects::Projects;
pub use projects::{Kept, Located};
pub use queue::{
    Blocker, BranchName, Cause, Complaint, Detail, Held, InstallStep, Item, MessageRef, Named, Queue, Target,
    UnreadStep,
};
pub use typed::{Typed, Unread};
pub use words::{Line, ShellLine, Title};

#[derive(Debug)]
pub struct Request {
    command: Command,
    workspace: Option<Given>,
    harness: Option<Given>,
}

#[derive(Debug)]
struct Words {
    spoken: Vec<Argument>,
    flagged: Option<Given>,
}

#[derive(strum::IntoStaticStr, Clone, Copy, Debug, PartialEq, Eq)]
#[strum(serialize_all = "kebab-case", prefix = "--")]
enum Flag {
    Workspace,
    Harness,
}

impl Request {
    pub fn parsed(arguments: impl Iterator<Item = Argument>) -> Result<Request, Failure> {
        let workspace = Words::heard(&arguments.collect::<Vec<Argument>>(), Flag::Workspace)?;
        let harness = Words::heard(&workspace.spoken, Flag::Harness)?;
        let command = Command::spoken(&harness.spoken)?;
        Ok(Request { command, workspace: workspace.flagged, harness: harness.flagged })
    }

    pub fn located(&self, variables: &Variables) -> Result<Located, Failure> {
        Projects::located(variables, self.workspace.as_ref(), self.harness.as_ref())
    }

    pub fn opened<O: Opens>(&self, located: &Located, opens: &O) -> O::Store {
        self.command.opened(located.kept(Kept::Store), opens)
    }

    pub fn command(&self) -> Command {
        self.command
    }
}

impl Words {
    fn heard(given: &[Argument], flag: Flag) -> Result<Words, Failure> {
        let found = given.iter().position(|word| word == <&str>::from(flag));
        found.map_or(Ok(Words { spoken: given.to_vec(), flagged: None }), |at| {
            let (before, after) = given.split_at(at);
            match after {
                [_flag, path, rest @ ..] => Ok(Words {
                    spoken: before.iter().chain(rest).cloned().collect(),
                    flagged: Some(Given::new(path.path())),
                }),
                [] | [_] => Err(Failure::Usage),
            }
        })
    }
}
