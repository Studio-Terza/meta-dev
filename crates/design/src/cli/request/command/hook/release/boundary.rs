use file_ports::Location;
use gh_ports::PullNumber;
use grammar::shell::{Plain, Reach};
use invariants::Ignoring;
use json_ports::{JsonFailure, Raw};
use machine::{Boxed, Edge, Read};

use super::super::super::Ground;
use super::{Merging, Opening, Pushes, Rereading, Respelled, Using};
use crate::cli::request::ignored::Ignored;
use crate::cli::request::{Kept, ShellLine};
use newtype::Wrapping;

#[derive(Debug, serde::Deserialize)]
#[serde(try_from = "Raw")]
pub struct Used {
    cwd: Location,
    tool: Tool,
}

#[derive(Debug, serde::Deserialize)]
struct Where {
    cwd: Location,
}

#[derive(Debug, serde::Deserialize)]
#[serde(tag = "tool_name", content = "tool_input")]
enum Tool {
    Bash(Input),
    Edit(Edited),
    MultiEdit(Edited),
    Write(Edited),
}

#[derive(Debug, Default, serde::Deserialize)]
struct Input {
    #[serde(default)]
    command: Option<ShellLine>,
}

#[derive(Debug, serde::Deserialize)]
struct Edited {
    file_path: Location,
}

impl TryFrom<Raw> for Used {
    type Error = JsonFailure;

    fn try_from(raw: Raw) -> Result<Used, JsonFailure> {
        let Where { cwd } = raw.decoded()?;
        Ok(Used { cwd, tool: raw.decoded()? })
    }
}

impl<'ground> Edge<&'ground Ground> for Used {
    type Next = Using<'ground>;

    fn take(self, ground: &'ground Ground) -> Using<'ground> {
        match self.tool {
            Tool::Bash(input) => {
                let places = input.pushed(ground, &ground.resolved(&self.cwd));
                let Some(pull) = input.merged(ground) else {
                    let pushes = Pushes::new(places, Merging { ground, merged: None });
                    return Using::Pushing(Boxed::new(pushes.take(Respelled::default())));
                };
                Using::Opening(Opening { local: ground.locals(), places, ground, pull })
            }
            Tool::Edit(Edited { file_path: path })
            | Tool::MultiEdit(Edited { file_path: path })
            | Tool::Write(Edited { file_path: path }) => {
                let kept = ground.kept(Kept::Local);
                let edited = Some(ground.resolved(&path)).filter(|file| *file != kept).map(Read::new);
                Using::Rereading(Rereading { local: Read::new(kept), edited, locals: ground.locals(), ground, path })
            }
        }
    }
}

impl Input {
    fn merged(&self, ground: &Ground) -> Option<PullNumber> {
        self.plain()?.merges().iter().find_map(|merged| ground.merged(merged))
    }

    fn pushed(&self, ground: &Ground, cwd: &Location) -> Vec<Location> {
        let pushes = self.plain().map_or_default(|plain| plain.pushes().to_vec());
        pushes.iter().filter_map(|pushed| ground.directed(cwd, pushed.directory())).map(|at| at.normalized()).collect()
    }

    fn plain(&self) -> Option<Plain> {
        Plain::read(self.command.as_ref()?.inner(), Reach::Plain).ignoring(Ignored::Unplain)
    }
}
