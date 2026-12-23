#![deny(clippy::wildcard_enum_match_arm)]

use failure_derive::Embedded;
use std::ffi::OsString;
use std::fmt::{self, Display};
use test_failure::{Embedded, Failed, Passed};

use console_ports::{Answer, Argument, Exit, Rehearsed, Variable};
use design::{Built, Cli, Failure};
use file_ports::{Location, Text};
use machine::{Answered, Asked, File};
use timer_ports::Wall;
use transcript_ports::ProjectSlug;

const HOME: &str = "/h";
const WORKSPACE: &str = "work";
const HARNESS: &str = "tmp";
const AGENT: &str = "work/agent";
const START: &str = "2026-12-02T00:00:00Z";
const SEARCHED: &str = "/h/.cargo/bin:/usr/bin";

#[derive(Embedded)]
#[embedded("stories.toml", "stories.txt")]
struct Goldens;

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
        let slug = ProjectSlug::from(&Location::from(HOME).join(WORKSPACE)).to_string();
        let named = [("HOME", HOME), ("PWD", HOME), ("SLUG", &slug), ("HARNESS", HARNESS), ("PATH", SEARCHED)];
        let argued = |word: &str| Argument::new(OsString::from(word));
        let variables = named.map(|(name, value)| Variable { name: argued(name), value: argued(value) });
        let environment = Rehearsed { variables: variables.into_iter().collect(), input: step.input.clone() };
        let rooted = ["--workspace", WORKSPACE, "--harness", HARNESS];
        let spoken = rooted.into_iter().chain(step.words.iter().map(AsRef::as_ref)).map(argued);
        let built = Built::new(step.built.as_ref().and_then(|head| head.to_string().parse().into_iter().next()));
        let uttered = Cli::new(&environment, built).recorded(spoken, self.at, &step.heard);
        let leaves = AsRef::<[Asked]>::as_ref(&uttered).iter().cloned().flat_map(Asked::leaves);
        let calls = Text::default().separating(leaves.map(|leaf| Home::leaf(&leaf)));
        uttered.made(|shown, outcome| {
            let ended = outcome.map_err(|failure: Failure| failure.to_string());
            let answer = Answer::from(ended.clone().map(|_done| Answer::from(Exit::Clean)));
            Text::told(&format_args!("{shown}{ended:?} {:?} {:?}\n{calls}", answer.code, answer.complaint))
        })
    }

    fn rooted(at: &Location) -> Location {
        match at.strip_prefix(&Location::from(HOME)) {
            Ok(inside) => inside,
            Err(_outside) => at.clone(),
        }
    }

    fn leaf(asked: &Asked) -> Text {
        let rooted = |file: &File| file.at(|at| Home::rooted(&at));
        let placed = |at: &Location| match Home::rooted(at) {
            agent if agent == Location::from(AGENT) => Location::default(),
            elsewhere => elsewhere,
        };
        Text::told(&match asked {
            Asked::Paused(pause) => format!("pause {pause}\n"),
            Asked::Said(line) => format!("say {line}\n"),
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
                calls.iter().map(|call| call.shown(placed).to_string()).collect::<Vec<String>>().concat()
            }
        })
    }
}

impl Story {
    fn shown(&self, home: &Home) -> impl Display {
        fmt::from_fn(|shown| {
            let steps = self.step.iter().map(|step| {
                let words = Text::from(" ").separating(&step.words);
                format!("$ {words} < {}\n{}", step.input, home.heard(step))
            });
            writeln!(shown, "## {}\n{}", self.name, Text::default().separating(steps))
        })
    }
}

#[test]
fn every_story_says_what_its_golden_says() -> Result<Passed, Failed> {
    let goldens = Goldens::tree();
    let home = Home { at: START.parse()? };
    let Stories { story } = goldens.cases(&Location::from("stories.toml"))?;
    let shown = story.iter().map(|told| told.shown(&home));
    goldens.golden(&Location::from("stories.txt")).checked(Text::default().separating(shown))
}
