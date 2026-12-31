use std::process::ExitCode;

use file_ports::Location;
use machine::{Answered, Driven, Exhausted, Played, Recordings, Tape};
use newtype_derive::{Deserialize, Display, Newtype};
use test_failure::Failed;
use worktrees::Clearing;

const START: &str = "2026-12-12T00:00:00Z";
const CHECKOUT: &str = "/w/main";

#[derive(json_derive::Foreign, Debug, serde::Deserialize)]
struct Stories {
    story: Vec<Story>,
}

#[derive(Debug, serde::Deserialize)]
struct Story {
    name: Text,
    heard: Vec<Answered>,
}

#[derive(Newtype, Deserialize, Display, Debug)]
struct Text(String);

impl Story {
    fn shown(&self) -> Result<Text, Failed> {
        let recordings = Recordings::new(self.heard.clone());
        let played = Clearing::new(Location::from(CHECKOUT)).driven(Tape::new(START.parse()?, &recordings));
        let told = match played {
            Played::Out(cleared) => cleared.to_string(),
            Played::Short(Exhausted) => String::from("asked more than was heard\n"),
        };
        Ok(Text(format!("## {}\n{told}\n", self.name)))
    }
}

#[test]
fn every_clearing_deletes_what_its_golden_says() -> Result<ExitCode, Failed> {
    let stories: Stories = test_failure::cases!("tests/stories.toml")?;
    let shown = stories.story.iter().map(|story| Ok(story.shown()?.0)).collect::<Result<String, Failed>>()?;
    test_failure::golden!("tests/stories.txt").checked(shown)
}
