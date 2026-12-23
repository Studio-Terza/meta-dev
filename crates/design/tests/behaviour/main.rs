#![deny(clippy::wildcard_enum_match_arm)]

use failure_derive::Embedded;
use std::ffi::{OsStr, OsString};
use std::process::ExitCode;
use test_failure::{Embedded, Failed};

use console_ports::{Argument, Heard, Shown, Variable, Variables};
use design::{Built, Cli, Failure};
use file_ports::Location;
use machine::{Answered, Asked};
use timer_ports::Wall;
use transcript_ports::ProjectSlug;

use words::{Spot, Text};

const HOME: &str = "/h";
const WORKSPACE: &str = "work";
const HARNESS: &str = "tmp";
const AGENT: &str = "work/agent";
const START: &str = "2026-12-02T00:00:00Z";
const SEARCHED: &str = "/h/.cargo/bin:/usr/bin";

#[derive(Embedded)]
#[embedded("stories.toml", "stories.txt")]
struct Goldens;

mod words {
    use file_ports::Location;
    use newtype_derive::{Deserialize, Display, Newtype};

    #[derive(Newtype, Deserialize, Display, Clone, Debug, Default, PartialEq, Eq)]
    pub struct Text(pub String);

    #[derive(Newtype, Clone, Debug, PartialEq, Eq)]
    pub struct Spot(pub Location);
}

#[derive(Debug, serde::Deserialize)]
struct Stories {
    story: Vec<Story>,
}

#[derive(Debug, serde::Deserialize)]
struct Story {
    name: Text,
    step: Vec<Step>,
}

#[derive(Debug, serde::Deserialize)]
struct Step {
    words: Vec<Text>,
    #[serde(default)]
    input: Text,
    #[serde(default)]
    heard: Vec<Answered>,
    #[serde(default)]
    built: Option<Text>,
}

#[derive(Debug)]
struct Home {
    at: Wall,
}

impl Home {
    fn heard(&self, step: &Step) -> Text {
        let slug = ProjectSlug::of(&format!("{HOME}/{WORKSPACE}"));
        let named = [
            ("HOME", OsString::from(HOME)),
            ("PWD", OsString::from(HOME)),
            ("SLUG", OsString::from(AsRef::<OsStr>::as_ref(&slug))),
            ("HARNESS", OsString::from(HARNESS)),
            ("PATH", OsString::from(SEARCHED)),
        ];
        let environment: Variables = named
            .map(|(name, value)| Variable::new(OsString::from(name), value))
            .into_iter()
            .collect::<Variables>()
            .hearing(Heard::new(step.input.0.clone()));
        let rooted = ["--workspace", WORKSPACE, "--harness", HARNESS].map(str::to_owned);
        let spoken = rooted
            .into_iter()
            .chain(step.words.iter().map(|word| word.0.clone()))
            .map(|word| Argument::new(OsString::from(word)));
        let built = Built::from(step.built.as_ref().map(|head| head.0.parse()));
        let uttered = Cli::new(&environment, built).recorded(spoken, self.at, &step.heard);
        let leaves = AsRef::<[Asked]>::as_ref(&uttered).iter().cloned().flat_map(Asked::leaves);
        let calls: String = leaves.map(|leaf| Home::leaf(&leaf).0).collect();
        uttered.made(|shown, outcome| {
            let ended = outcome.map_err(|failure: Failure| failure.to_string());
            let answer = console_ports::Answer::reported(ended.as_ref()).showing(shown.read());
            let told = answer.made(|_shown, complaint, code| format!("{code:?} {:?}", complaint.read()));
            Text(format!("{}{ended:?} {told}\n{calls}", shown.read()))
        })
    }

    fn placed(at: &Location) -> Location {
        let Spot(shown) = Spot(at.clone()).rooted();
        let elsewhere = Some(shown).filter(|directory| *directory != Location::from(AGENT));
        elsewhere.unwrap_or_default()
    }

    fn leaf(asked: &Asked) -> Text {
        let rooted = |file: &machine::File| file.at(|at| Spot(at).rooted().0).display().to_string();
        Text(match asked {
            Asked::Paused(pause) => format!("pause {pause}\n"),
            Asked::Said(line) => format!("say {}\n", line.read()),
            Asked::Read(file) => format!("read {}\n", rooted(file)),
            Asked::ReadFrom(file, from) => format!("read {} from {from:?}\n", rooted(file)),
            Asked::Tailed(file, length, bound) => {
                format!("tail {} last {length:?} within {bound}\n", rooted(file))
            }
            Asked::Statted(file) => format!("stat {}\n", rooted(file)),
            Asked::Listed(file) => format!("list {}\n", rooted(file)),
            Asked::Made(file) => format!("make {}\n", rooted(file)),
            Asked::Locked(file) => format!("lock {}\n", rooted(file)),
            Asked::Unlocked(file) => format!("unlock {}\n", rooted(file)),
            Asked::Wrote(file, text) | Asked::Appended(file, text) => format!("file {}:\n{text}\n", rooted(file)),
            Asked::Fetched(statement) => format!("fetch {statement:?}\n"),
            Asked::Committed(statements) => {
                statements.iter().map(|statement| format!("commit {statement:?}\n")).collect::<Vec<String>>().concat()
            }
            Asked::All(_flattened) => String::new(),
            Asked::Ran(calls) => {
                calls.iter().map(|call| call.shown(Home::placed).to_string()).collect::<Vec<String>>().concat()
            }
        })
    }
}

impl Spot {
    fn rooted(&self) -> Spot {
        Spot(match self.0.strip_prefix(&Location::from(HOME)) {
            Ok(inside) => inside,
            Err(_outside) => self.0.clone(),
        })
    }
}

impl Story {
    fn all() -> Result<Vec<Story>, Failed> {
        Ok(Goldens::tree().cases(&Location::from("stories.toml")).map(|stories: Stories| stories)?.story)
    }

    fn shown(&self, home: &Home) -> Shown {
        let steps: Vec<String> = self
            .step
            .iter()
            .map(|step| {
                let words: Vec<&str> = step.words.iter().map(|word| word.0.as_str()).collect();
                format!("$ {} < {}\n{}", words.join(" "), step.input, home.heard(step))
            })
            .collect();
        Shown::said(format!("## {}\n{}\n", self.name, steps.concat()))
    }
}

#[test]
fn every_story_says_what_its_golden_says() -> Result<ExitCode, Failed> {
    let home = Home { at: Wall::read(START).ok_or("the stories' start is not a time")? };
    let shown: String = Story::all()?.iter().map(|story| story.shown(&home).read().to_owned()).collect();
    Goldens::tree().golden(&Location::from("stories.txt")).checked(shown)
}
