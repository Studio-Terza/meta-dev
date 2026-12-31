use std::process::ExitCode;

use console_ports::Shown;
use file_ports::{Location, Root, Text};
use json_ports::Json;
use machine::{Answered, Played, Recordings, Refusal, Tape};
use spec::{Edit, Lane, Spec};
use test_failure::{Failed, Passed};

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
        let tape = Tape::new("2026-12-12T00:00:00Z".parse()?, &recordings);
        let ruled = match self.edit.answered(Root::from(home), local, tape) {
            Played::Out(Some(misread)) => format!("refused {}", Json::Compact.written(&misread)?),
            Played::Out(None) => String::from("accepted"),
            Played::Short(exhausted) => exhausted.to_string(),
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

#[test]
fn the_specs_that_read_say_the_lane_of_each_detail_and_which_are_done() -> Result<ExitCode, Failed> {
    let texts = ["about = 1", include_str!("lanes.toml")].map(|text| Ok(Text::new(text.to_owned())));
    let specs = Spec::read([Err(Refusal::Missing)].into_iter().chain(texts).collect());
    let cited = ["lanes#D1", "lanes#D2", "lanes#D3", "lanes#D4", "other#D1"].map(str::parse);
    let details = cited.into_iter().collect::<Result<Vec<_>, _>>()?;
    let valued = specs.iter().flat_map(|spec| details.iter().map(|each| (spec.lane(each), spec.finishing(each))));
    let lanes = [(Some(Lane::Core), specs.first()), (Some(Lane::Secondary), None), (Some(Lane::Thesis), None)];
    Passed::equal(&valued.collect::<Vec<_>>(), &[lanes.as_slice(), &[(None, None); 2]].concat())
}
