use std::process::ExitCode;

use console_ports::Shown;
use file_ports::{Location, Root};
use json_ports::Json;
use recordings::{Answered, Recordings};
use spec::Edit;
use test_failure::Failed;

#[derive(json_derive::Foreign, Debug, serde::Deserialize)]
struct Stories {
    story: Vec<Story>,
}

#[derive(Debug, serde::Deserialize)]
struct Story {
    name: Shown,
    edit: Edit,
    heard: Vec<Answered>,
}

impl Story {
    fn shown(self) -> Result<Shown, Failed> {
        let recordings = Recordings::new(self.heard);
        let [home, local] = ["/h", "/h/w/.meta/local.toml"].map(Location::from);
        let ruled = match self.edit.answered(Root::from(home), local, &recordings) {
            Some(misread) => format!("refused {}", Json::Compact.written(&misread)?),
            None => String::from("accepted"),
        };
        Ok(Shown::said(format_args!("## {}\n{}{ruled}\n\n", self.name, recordings.told())))
    }
}

#[test]
fn every_edit_is_accepted_or_refused_as_its_golden_says() -> Result<ExitCode, Failed> {
    let stories: Stories = test_failure::cases!("tests/stories.toml")?;
    let shown = stories.story.into_iter().map(|story| Ok(story.shown()?.to_string()));
    test_failure::golden!("tests/stories.txt").checked(shown.collect::<Result<String, Failed>>()?)
}
