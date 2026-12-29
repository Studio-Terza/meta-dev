mod bars;
mod churn;
mod cited;
mod command;
mod findings;
mod ground;
pub(crate) mod ignored;
mod local;
mod persistence;
mod queue;
mod spec;
mod typed;
mod words;

use console_ports::{Argument, Environment, Heard, Variables};
use file_ports::Location;
use grammar::Grammar;
use machine::{Answerer, Tape};

use super::built::Built;
use super::failure::Failure;
use super::uttered::Uttered;
pub(crate) use bars::{Barred, Judgment, Viewed};
pub(crate) use churn::{Diffed, Measuring, Traced};
pub use command::Unread;
use command::{Command, Config};
pub(crate) use findings::Findings;
pub use ground::{Ground, Homed, Kept, Transcripts};
pub use local::{Local, Locals, Origin};
pub(crate) use queue::{
    BranchName, Cause, Churned, Complaint, Detail, InstallStep, Listed, MessageRef, Named, Queue, QueuePatch, Raising,
    Scheduled, Target,
};
pub(crate) use spec::{Missed, Spec};
pub use typed::Typed;
pub use words::{Encoded, Line, Reason, Sha, ShellLine};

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

    pub fn ground(&self, variables: Variables) -> Result<Ground, Failure> {
        let config = Config::parsed(Config::WRITTEN).map_err(Failure::Unconfigured)?;
        Ground::new(variables, config, self.workspace.as_ref(), self.harness.as_ref())
    }

    pub fn heard(&self, environment: &impl Environment) -> Result<Option<Heard>, Failure> {
        self.command.heard(environment)
    }

    pub fn written<A: Answerer>(
        &self,
        heard: Option<&Heard>,
        ground: &Ground,
        built: Built,
        tape: Tape<'_, A>,
    ) -> Result<Uttered, Failure> {
        self.command.clone().written(heard, ground, built, tape)
    }
}

impl Words {
    fn heard(given: &[Argument], flag: Flag) -> Result<Words, Failure> {
        let found = given.iter().position(|word| word.as_os_str() == <&str>::from(flag));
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
