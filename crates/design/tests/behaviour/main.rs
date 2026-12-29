#![deny(clippy::wildcard_enum_match_arm)]

use std::cell::RefCell;
use std::ffi::{OsStr, OsString};
use std::process::ExitCode;
use std::slice::Iter;
use test_failure::Failed;

use console_ports::{Argument, Complaint, Heard, Shown, Variable, Variables};
use design::{Built, Cli, Failure};
use file_ports::Location;
use machine::{Answered, Answerer, Asked, Exhausted};
use newtype::{Newtype, Wrapping};
use newtype_derive::{Deserialize, Display, Newtype};
use pipeline::Measure;
use timer_ports::Wall;
use transcript_ports::ProjectSlug;

const HOME: &str = "/h";
const WORKSPACE: &str = "work";
const HARNESS: &str = "tmp";
const AGENT: &str = "work/agent";
const START: &str = "2026-12-02T00:00:00Z";
const SEARCHED: &str = "/h/.cargo/bin:/usr/bin";

#[derive(Newtype, Deserialize, Display, Clone, Debug, Default, PartialEq, Eq)]
struct Text(String);

#[derive(Newtype, Clone, Debug, PartialEq, Eq)]
struct Spot(Location);

#[derive(Debug)]
struct Recorder<'step> {
    heard: RefCell<Iter<'step, Answered>>,
    asked: RefCell<Vec<Asked>>,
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

impl Answerer for Recorder<'_> {
    fn answered(&self, asked: &Asked, _now: Wall) -> Result<Answered, Exhausted> {
        self.asked.borrow_mut().joining(vec![asked.clone()]);
        self.heard.borrow_mut().next().cloned().ok_or(Exhausted)
    }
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
        let recorder = Recorder { heard: RefCell::new(step.heard.iter()), asked: RefCell::default() };
        let uttered = Cli::new(&environment, built).recorded(spoken, self.at, &recorder);
        let shown = AsRef::<Shown>::as_ref(&uttered).clone();
        let leaves = recorder.asked.into_inner().into_iter().flat_map(Asked::leaves);
        let calls: String = leaves.map(|leaf| Home::leaf(&leaf).0).collect();
        let ended = uttered.ended().map_err(|failure: Failure| failure.to_string());
        let answer = console_ports::Answer::reported(ended.as_ref()).showing(shown.read());
        let complaint: &Complaint = answer.as_ref();
        Text(format!("{}{ended:?} {:?} {:?}\n{calls}", shown.read(), answer.code(), complaint.read()))
    }

    fn leaf(asked: &Asked) -> Text {
        let rooted = |file: &machine::File| Spot(file.inner().clone()).rooted().0.display().to_string();
        Text(match asked {
            Asked::Paused(pause) => format!("pause {}\n", pause.inner()),
            Asked::Said(line) => format!("say {}\n", line.read()),
            Asked::Read(file) => format!("read {}\n", rooted(file)),
            Asked::ReadFrom(file, from) => format!("read {} from {}\n", rooted(file), from.inner()),
            Asked::Tailed(file, length, bound) => {
                format!("tail {} last {} within {}\n", rooted(file), length.inner(), bound.inner())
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
            Asked::Ran(calls) => calls
                .iter()
                .map(|call| {
                    let spoken = [call.program().to_owned()].into_iter().chain(
                        call.arguments().iter().map(|word| Spot(Location::new(word)).rooted().0.display().to_string()),
                    );
                    let Spot(shown) = Spot(call.directory().clone()).rooted();
                    let elsewhere = Some(shown).filter(|directory| *directory != Location::from(AGENT));
                    let place = elsewhere.map_or_else(String::new, |directory| format!(" in {}", directory.display()));
                    let fed = call.input().map_or_else(String::new, |prompt| format!(" fed:\n{prompt}\n"));
                    let after = *call.timeout().inner();
                    format!("+{after} {}{place}{fed}\n", spoken.collect::<Vec<_>>().join(" "))
                })
                .collect::<Vec<String>>()
                .concat(),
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
        Ok(test_failure::cases!("tests/behaviour/stories.toml").map(|stories: Stories| stories)?.story)
    }

    fn shown(&self, home: &Home) -> Text {
        let steps: Vec<String> = self
            .step
            .iter()
            .map(|step| {
                let words: Vec<&str> = step.words.iter().map(|word| word.0.as_str()).collect();
                format!("$ {} < {}\n{}", words.join(" "), step.input, home.heard(step))
            })
            .collect();
        Text(format!("## {}\n{}\n", self.name, steps.concat()))
    }
}

#[test]
fn every_story_says_what_its_golden_says() -> Result<ExitCode, Failed> {
    let home = Home { at: Wall::read(START).ok_or("the stories' start is not a time")? };
    let shown: String = Story::all()?.iter().map(|story| story.shown(&home).0).collect();
    test_failure::golden!("tests/behaviour/stories.txt").checked(shown)
}
