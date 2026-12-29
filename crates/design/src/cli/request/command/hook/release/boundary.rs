use file_ports::Location;
use gh_ports::PullNumber;
use grammar::shell::{Act, Reach};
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
        self.acts().iter().find_map(|act| {
            let Act::Merged(merged) = act else { return None };
            ground.merged(merged)
        })
    }

    fn pushed(&self, ground: &Ground, cwd: &Location) -> Vec<Location> {
        let acts = self.acts();
        let pushes = acts.iter().filter_map(|act| {
            let Act::Pushed { directory } = act else { return None };
            ground.directed(cwd, directory)
        });
        pushes.map(|at| at.normalized()).collect()
    }

    fn acts(&self) -> Vec<Act> {
        let command = self.command.as_ref().map(Wrapping::inner);
        let read = command.and_then(|line| Act::read(line, Reach::Plain).ignoring(Ignored::Unplain));
        read.unwrap_or_default()
    }
}
