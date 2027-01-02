use std::process::ExitCode;

use console_ports::Shown;
use file_ports::Location;
use machine::Driven;
use recordings::{Answered, Recordings};
use test_failure::{Cases, Failed};
use worktrees::Clearing;

const CHECKOUT: &str = "/w/main";

#[derive(json_derive::Foreign, Debug, serde::Deserialize)]
struct Stories {
    story: Vec<Story>,
}

#[derive(Debug, serde::Deserialize)]
struct Story {
    name: Shown,
    heard: Vec<Answered>,
}

impl Story {
    fn shown(&self) -> Result<String, Failed> {
        let cleared = Clearing::new(Location::from(CHECKOUT)).driven(&Recordings::new(self.heard.clone()));
        Ok(format!("## {}\n{}\n", self.name, Cases::ended(cleared)?))
    }
}

#[test]
fn every_clearing_deletes_what_its_golden_says() -> Result<ExitCode, Failed> {
    let stories: Stories = test_failure::Cases::read("tests/stories.toml")?;
    let shown = stories.story.iter().map(Story::shown).collect::<Result<String, Failed>>()?;
    test_failure::Golden::read("tests/stories.txt")?.checked(shown)
}
