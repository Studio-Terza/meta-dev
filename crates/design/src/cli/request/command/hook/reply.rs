use console_ports::Shown;
use json_derive::Ours;
use json_ports::Json;

use crate::Outcome;
use crate::cli::failure::Failure;
use crate::cli::uttered::Uttered;

#[derive(Debug)]
pub enum Reply {
    Pass(Outcome),
    Block { reason: Shown },
}

#[derive(Debug, serde::Serialize, Ours)]
struct Envelope {
    decision: Decision,
    reason: Shown,
}

#[derive(Clone, Copy, Debug, serde::Serialize, Ours)]
enum Decision {
    #[serde(rename = "block")]
    Block,
}

impl Reply {
    pub fn uttered(self) -> Result<Uttered, Failure> {
        match self {
            Reply::Pass(outcome) => Ok(Uttered::silent(Ok(outcome))),
            Reply::Block { reason } => {
                let envelope = Envelope { decision: Decision::Block, reason };
                let json = Json::Compact.written(&envelope).map_err(Failure::Render)?;
                Ok(Uttered::new(Shown::said(format_args!("{json}\n")), Ok(Outcome::Blocked)))
            }
        }
    }
}
