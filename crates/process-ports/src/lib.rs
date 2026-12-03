#![deny(clippy::wildcard_enum_match_arm)]

use std::num::ParseIntError;

use dispatch_ports::{Pid, Ran};
use file_ports::Location;
use grammar::lines::Lines;
use machine::Request;

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = "pgrep", words("-f", "--", pattern), timeout = 30, answer = ran)]
pub struct Matching {
    pub pattern: String,
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = "kill", words("-TERM", "--", pid), timeout = 30, answer = ran)]
pub struct Terminate {
    pub pid: Pid,
    pub directory: Location,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Running {
    pids: Vec<Pid>,
}

#[derive(Debug, thiserror::Error)]
pub enum Unseen {
    #[error("pgrep did not answer")]
    Unrun,
    #[error("pgrep failed: {0}")]
    Failed(String),
    #[error("pgrep printed a line that is no process id")]
    Unnumbered(#[from] ParseIntError),
}

impl Running {
    pub fn seen(ran: Option<Ran>) -> Result<Running, Unseen> {
        match ran {
            Some(Ran::Succeeded(printed)) => {
                let lines = Lines::from(printed.read()).into_iter();
                let pids = lines.map(|line| line.parse().map(Pid::new)).collect::<Result<Vec<Pid>, ParseIntError>>()?;
                Ok(Running { pids })
            }
            Some(Ran::Failed(printed, complained)) => {
                let said = [printed.read(), complained.read()].concat();
                if said.is_empty() { Ok(Running::default()) } else { Err(Unseen::Failed(said)) }
            }
            Some(Ran::Overdue) | None => Err(Unseen::Unrun),
        }
    }

    #[must_use]
    pub fn pids(&self) -> &[Pid] {
        &self.pids
    }
}
