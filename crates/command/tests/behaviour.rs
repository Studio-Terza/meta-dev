use std::process::ExitCode;

use command::{Scratch, Typed};
use console_ports::Shown;
use file_ports::Location;
use json_derive::{Foreign, Ours};
use json_ports::{Format, Json};
use machine::Edge;
use newtype_derive::{Deserialize, Newtype};
use test_failure::{Failed, Passed};

const SCRATCH: &str = "/t/harness";

#[derive(Foreign, Debug, serde::Deserialize)]
struct Stories {
    story: Vec<Story>,
}

#[derive(Debug, serde::Deserialize)]
struct Story {
    name: Text,
    commands: Vec<Text>,
}

#[derive(Newtype, Deserialize, Debug)]
struct Text(String);

#[derive(Ours, Debug, serde::Serialize)]
struct Asked {
    tool_input: Input,
}

#[derive(Ours, Debug, serde::Serialize)]
struct Input {
    command: Shown,
}

impl Text {
    fn told(&self) -> Result<Text, Failed> {
        let Text(command) = self;
        let asked = Json::Compact.written(&Asked { tool_input: Input { command: Shown::said(command) } })?;
        let typed: Typed = Json::read(&asked.to_string())?;
        let ruled = typed.take(&Scratch::new(Location::from(SCRATCH)));
        Ok(Text(format!("$ {command}\n{}", ruled.shown()?)))
    }
}

impl Story {
    fn shown(&self) -> Result<Text, Failed> {
        let told = self.commands.iter().map(|command| Ok(command.told()?.0)).collect::<Result<String, Failed>>()?;
        Ok(Text(format!("## {}\n{told}\n", self.name.0)))
    }
}

#[test]
fn every_command_is_answered_as_its_golden_says() -> Result<ExitCode, Failed> {
    let stories: Stories = test_failure::cases!("tests/stories.toml")?;
    let shown = stories.story.iter().map(|story| Ok(story.shown()?.0)).collect::<Result<String, Failed>>()?;
    test_failure::golden!("tests/stories.txt").checked(shown)
}

#[test]
fn input_that_holds_no_command_is_not_read() -> Result<ExitCode, Failed> {
    Passed::equal(&Json::read::<Typed>(r#"{"tool_input":{}}"#).is_err(), &true)
}
