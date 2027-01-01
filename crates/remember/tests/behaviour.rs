use std::process::ExitCode;

use console_ports::Shown;
use file_ports::Location;
use json_ports::{Format, Json};
use machine::Read;
use recordings::{Answered, Recordings};
use remember::{Failure, Places, Recall, Stopping};
use test_failure::Failed;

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
    fn told(&self, heard: &Recordings) -> Result<Result<Option<Shown>, Failure>, Failed> {
        let [transcripts, tasks, meta] = ["/h/t", "/h/tasks", "/h/w/.meta"].map(Location::from);
        let places = Places::new(transcripts, Some(tasks), meta);
        let record = Read::new(Location::from("/h/w/recall.toml"));
        let recalled = |recall: Recall| recall.answered(places.clone(), record, heard).map(Some);
        Ok(match &self.ran {
            Running::Stop(input) => Json::read::<Stopping>(&input.to_string())?.answered(places, heard),
            Running::Measured => recalled(Recall::Measured),
            Running::Checked => recalled(Recall::Checked),
        })
    }

    fn shown(&self) -> Result<Shown, Failed> {
        let heard = Recordings::new(self.heard.iter().flatten().cloned().collect());
        let told = match self.told(&heard)? {
            Ok(Some(shown)) => format!("told:\n{shown}"),
            Ok(None) => String::from("told nothing"),
            Err(failure) => format!("failed: {failure}"),
        };
        Ok(Shown::said(format_args!("## {}\n{}{told}\n\n", self.name, heard.told())))
    }
}

#[test]
fn every_story_asks_and_tells_what_its_golden_says() -> Result<ExitCode, Failed> {
    let stories: Stories = test_failure::Cases::read("tests/stories.toml")?;
    let shown = stories.story.iter().map(|story| Ok(story.shown()?.to_string())).collect::<Result<String, Failed>>()?;
    test_failure::Golden::read("tests/stories.txt")?.checked(shown)
}
