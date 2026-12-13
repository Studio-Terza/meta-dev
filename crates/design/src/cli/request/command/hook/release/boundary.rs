use gh_ports::PullNumber;
use grammar::shell::{Plain, Reach};
use invariants::Ignoring;
use json_ports::{JsonFailure, Raw};

use super::super::super::Ground;
use crate::cli::request::ignored::Ignored;
use crate::cli::request::{Given, Place, ShellLine};

#[derive(Debug, serde::Deserialize)]
#[serde(try_from = "Raw")]
pub struct Used {
    cwd: Given,
    tool: Tool,
}

#[derive(Debug, serde::Deserialize)]
struct Where {
    cwd: Given,
}

#[derive(Debug, serde::Deserialize)]
#[serde(tag = "tool_name", content = "tool_input")]
pub enum Tool {
    Bash(Input),
    Edit(Edited),
    MultiEdit(Edited),
    Write(Edited),
}

#[derive(Debug, Default, serde::Deserialize)]
pub struct Input {
    #[serde(default)]
    command: Option<ShellLine>,
}

#[derive(Debug, serde::Deserialize)]
pub struct Edited {
    file_path: Given,
}

impl TryFrom<Raw> for Used {
    type Error = JsonFailure;

    fn try_from(raw: Raw) -> Result<Used, JsonFailure> {
        let Where { cwd } = raw.decoded()?;
        Ok(Used { cwd, tool: raw.decoded()? })
    }
}

impl Used {
    pub fn made<'held, Held>(&'held self, built: impl FnOnce(&'held Tool, &'held Given) -> Held) -> Held {
        built(&self.tool, &self.cwd)
    }
}

impl Input {
    pub fn merged(&self, ground: &Ground) -> Option<PullNumber> {
        self.plain()?.merges().iter().find_map(|merged| ground.merged(merged))
    }

    pub fn pushed(&self, ground: &Ground, cwd: &Place) -> Vec<Place> {
        let pushes = self.plain().map_or_default(|plain| plain.pushes().to_vec());
        let directed = pushes.iter().filter_map(|pushed| pushed.made(|directory| ground.directed(cwd, directory)));
        directed.map(|at| at.normalised()).collect()
    }

    fn plain(&self) -> Option<Plain> {
        self.command.as_ref()?.plain(Reach::Plain).ignoring(Ignored::Unplain)
    }
}

impl Edited {
    pub fn made<'held, Held>(&'held self, built: impl FnOnce(&'held Given) -> Held) -> Held {
        built(&self.file_path)
    }
}
