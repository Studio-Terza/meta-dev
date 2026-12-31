use std::process::ExitCode;

use console_ports::Shown;
use file_ports::{Location, Root};
use json_ports::{Format, Json};
use machine::{Answered, Played, Recordings, Tape};
use remember::{Failure, Places, Recall, Stopping};
use test_failure::Failed;

const START: &str = "2026-12-12T00:00:00Z";

#[derive(json_derive::Foreign, Debug, serde::Deserialize)]
struct Stories {
    story: Vec<Story>,
}

#[derive(Debug, serde::Deserialize)]
struct Story {
    name: Shown,
    ran: Running,
    heard: Vec<Vec<Answered>>,
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
enum Running {
    Stop(Shown),
    Measured,
    Checked,
}

impl Story {
    fn played(&self, tape: Tape<'_, Recordings>) -> Result<Played<Result<Option<Shown>, Failure>>, Failed> {
        let [home, transcripts, tasks, meta] =
            ["/h", "/h/t", "/h/tasks", "/h/w/.meta"].map(|place| Root::from(Location::from(place)));
        let places = Places::new(home, transcripts, Some(tasks), meta);
        let recalled = |recall: Recall, on: Tape<'_, Recordings>| {
            let played = recall.answered(&places, Location::from("/h/w/recall.toml"), on);
            match played {
                Played::Out(told) => Played::Out(told.map(Some)),
                Played::Short(exhausted) => Played::Short(exhausted),
            }
        };
        Ok(match &self.ran {
            Running::Stop(input) => Json::read::<Stopping>(&input.to_string())?.answered(places.clone(), tape),
            Running::Measured => recalled(Recall::Measured, tape),
            Running::Checked => recalled(Recall::Checked, tape),
        })
    }

    fn shown(&self) -> Result<Shown, Failed> {
        let heard = Recordings::new(self.heard.iter().flatten().cloned().collect());
        let told = match self.played(Tape::new(START.parse()?, &heard))? {
            Played::Out(Ok(Some(shown))) => format!("told:\n{shown}"),
            Played::Out(Ok(None)) => String::from("told nothing"),
            Played::Out(Err(failure)) => format!("failed: {failure}"),
            Played::Short(exhausted) => exhausted.to_string(),
        };
        Ok(Shown::said(format_args!("## {}\n{}{told}\n\n", self.name, heard.told())))
    }
}

#[test]
fn every_story_asks_and_tells_what_its_golden_says() -> Result<ExitCode, Failed> {
    let stories: Stories = test_failure::cases!("tests/stories.toml")?;
    let shown = stories.story.iter().map(|story| Ok(story.shown()?.to_string())).collect::<Result<String, Failed>>()?;
    test_failure::golden!("tests/stories.txt").checked(shown)
}
