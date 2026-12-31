use console_ports::Shown;
use json_derive::Ours;
use json_ports::Json;

use crate::cli::failure::Failure;

#[derive(Debug, serde::Serialize, Ours)]
pub struct Reply {
    decision: Decision,
    reason: Shown,
}

#[derive(Clone, Copy, Debug, serde::Serialize, Ours)]
enum Decision {
    #[serde(rename = "block")]
    Block,
}

impl Reply {
    pub fn blocking(reason: Option<Shown>) -> Result<Shown, Failure> {
        let reply = reason.map(|told| Json::Compact.written(&Reply { decision: Decision::Block, reason: told }));
        let json = reply.transpose().map_err(Failure::Render)?;
        Ok(json.map_or_default(|text| Shown::said(format_args!("{text}\n"))))
    }
}
