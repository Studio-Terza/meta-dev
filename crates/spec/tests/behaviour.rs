use std::process::ExitCode;

use console_ports::Shown;
use file_ports::Location;
use json_ports::Json;
use recordings::{Answered, Recordings};
use spec::Edit;
use test_failure::{Cases, Failed};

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
        let answered = self.edit.answered(home, local, &recordings).map_err(|refused| refused.to_string());
        let ruled = answered.and_then(|misread| match misread {
            Some(misread) => {
                let written = Json::Compact.written(&misread).map_err(|unwritten| unwritten.to_string());
                written.map(|misread| format!("refused {misread}\n"))
            }
            None => Ok(String::from("accepted\n")),
        });
        Ok(Shown::said(format_args!("## {}\n{}{}\n", self.name, recordings.told(), Cases::ended(ruled)?)))
    }
}

#[test]
fn every_edit_is_accepted_or_refused_as_its_golden_says() -> Result<ExitCode, Failed> {
    let stories: Stories = test_failure::Cases::read("tests/stories.toml")?;
    let shown = stories.story.into_iter().map(|story| Ok(story.shown()?.to_string()));
    test_failure::Golden::read("tests/stories.txt")?.checked(shown.collect::<Result<String, Failed>>()?)
}
