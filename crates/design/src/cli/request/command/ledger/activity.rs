use std::str::FromStr;

use design_messages::ToolSpent;
use grammar::shell::{Plain, Ran};
use invariants::Ignoring;
use newtype::{Ours, Wrapping};

use crate::cli::request::ignored::Ignored;

#[derive(Ours, serde::Serialize, strum::Display, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum Activity {
    Read,
    Write,
    Coordinate,
    Verify,
    Wait,
    Reason,
}

#[derive(strum::EnumString, Clone, Copy, Debug)]
enum Tool {
    #[strum(
        serialize = "Read",
        serialize = "Grep",
        serialize = "Glob",
        serialize = "WebFetch",
        serialize = "WebSearch"
    )]
    Looked,
    #[strum(serialize = "Edit", serialize = "Write", serialize = "MultiEdit", serialize = "NotebookEdit")]
    Wrote,
    #[strum(serialize = "TaskOutput", serialize = "ScheduleWakeup", serialize = "Monitor")]
    Waited,
    #[strum(serialize = "Bash")]
    Shell,
}

#[derive(strum::EnumString, Clone, Copy, Debug)]
#[strum(serialize_all = "lowercase")]
enum Program {
    Cargo,
    Design,
    Gh,
    Git,
    Sleep,
    Until,
}

#[derive(strum::EnumString, Clone, Copy, Debug)]
#[strum(serialize_all = "kebab-case")]
enum Looking {
    Log,
    Show,
    Diff,
    Status,
    Blame,
    RevParse,
    LsFiles,
    Grep,
    Branch,
    Api,
    Lint,
}

#[derive(strum::EnumString, Clone, Copy, Debug)]
#[strum(serialize_all = "lowercase")]
enum Watching {
    Run,
}

impl Activity {
    pub fn of(tools: &[&ToolSpent]) -> Activity {
        tools.iter().map(|tool| Activity::used(tool)).max().unwrap_or(Activity::Reason)
    }

    fn used(tool: &ToolSpent) -> Activity {
        match Tool::from_str(tool.name().inner()).ignoring(Ignored::Unclassed) {
            Some(Tool::Looked) => Activity::Read,
            Some(Tool::Wrote) => Activity::Write,
            Some(Tool::Waited) => Activity::Wait,
            Some(Tool::Shell) => {
                let plain = tool.target().and_then(|command| Plain::read(command.read()).ignoring(Ignored::Unclassed));
                plain
                    .map_or(Activity::Read, |read| read.ran().iter().map(Activity::ran).max().unwrap_or(Activity::Read))
            }
            None => Activity::Coordinate,
        }
    }

    fn ran(ran: &Ran) -> Activity {
        let verb = |kind: fn(&str) -> bool| ran.verb().is_some_and(kind);
        let looking = |spoken: &str| Looking::from_str(spoken).ignoring(Ignored::Unclassed).is_some();
        let watching = |spoken: &str| Watching::from_str(spoken).ignoring(Ignored::Unclassed).is_some();
        match Program::from_str(ran.program()).ignoring(Ignored::Unclassed) {
            Some(Program::Cargo) => Activity::Verify,
            Some(Program::Design) if verb(looking) => Activity::Verify,
            Some(Program::Sleep | Program::Until) => Activity::Wait,
            Some(Program::Gh) if verb(watching) => Activity::Wait,
            Some(Program::Gh | Program::Git) if verb(looking) => Activity::Read,
            Some(Program::Gh | Program::Git | Program::Design) => Activity::Coordinate,
            None => Activity::Read,
        }
    }
}
