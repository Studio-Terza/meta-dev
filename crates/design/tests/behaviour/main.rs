#![deny(clippy::wildcard_enum_match_arm)]

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use test_failure::Failed;

use console_ports::{Argument, Complaint, Heard, Shown, Variable, Variables};
use design::{Built, Cli, Failure};
use machine::{Answered, Asked};
use newtype::Wrapping;
use serde::Deserialize as Deserialized;
use timer_ports::Wall;
use transcript_ports::ProjectSlug;

use words::{Spot, Text};

const HOME: &str = "/h";
const WORKSPACE: &str = "work";
const HARNESS: &str = "tmp";
const AGENT: &str = "work/agent";
const START: &str = "2026-12-02T00:00:00Z";

mod words {
    use std::path::PathBuf;

    use newtype::{Deserialize, Display, Newtype};

    #[derive(Newtype, Deserialize, Display, Clone, Debug, Default, PartialEq, Eq)]
    pub struct Text(pub String);

    #[derive(Newtype, Deserialize, Clone, Debug, PartialEq, Eq)]
    pub struct Spot(pub PathBuf);
}

#[derive(Debug, Deserialized)]
struct Stories {
    story: Vec<Story>,
}

#[derive(Debug, Deserialized)]
struct Story {
    name: Text,
    step: Vec<Step>,
}

#[derive(Debug, Deserialized)]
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
        let shown = AsRef::<Shown>::as_ref(&uttered).clone();
        let leaves = AsRef::<[Asked]>::as_ref(&uttered).iter().cloned().flat_map(Asked::leaves);
        let calls: String = leaves.map(|leaf| Home::leaf(&leaf).0).collect();
        let ended = uttered.ended().map_err(|failure: Failure| failure.to_string());
        let answer = console_ports::Answer::reported(ended.as_ref()).showing(shown.read());
        let complaint: &Complaint = answer.as_ref();
        Text(format!("{}{ended:?} {:?} {:?}\n{calls}", shown.read(), answer.code(), complaint.read()))
    }

    fn leaf(asked: &Asked) -> Text {
        let rooted = |file: &machine::File| {
            Spot(AsRef::<Path>::as_ref(file.inner()).to_path_buf()).rooted().0.display().to_string()
        };
        Text(match asked {
            Asked::Paused(pause) => format!("pause {}\n", pause.into_inner()),
            Asked::Said(line) => format!("say {}\n", line.read()),
            Asked::Read(file) => format!("read {}\n", rooted(file)),
            Asked::ReadFrom(file, from) => format!("read {} from {}\n", rooted(file), from.into_inner()),
            Asked::Tailed(file, length, bound) => {
                format!("tail {} last {} within {}\n", rooted(file), length.into_inner(), bound.into_inner())
            }
            Asked::Statted(file) => format!("stat {}\n", rooted(file)),
            Asked::Resolved(file) => format!("resolve {}\n", rooted(file)),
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
                        call.arguments().iter().map(|word| Spot(PathBuf::from(word)).rooted().0.display().to_string()),
                    );
                    let Spot(shown) = Spot(AsRef::<Path>::as_ref(call.directory()).to_path_buf()).rooted();
                    let elsewhere = Some(shown).filter(|directory| *directory != Path::new(AGENT));
                    let place = elsewhere.map_or_else(String::new, |directory| format!(" in {}", directory.display()));
                    let fed = call.input().map_or_else(String::new, |prompt| format!(" fed:\n{prompt}\n"));
                    let after = call.timeout().into_inner();
                    format!("+{after} {}{place}{fed}\n", spoken.collect::<Vec<_>>().join(" "))
                })
                .collect::<Vec<String>>()
                .concat(),
        })
    }
}

impl Spot {
    fn rooted(&self) -> Spot {
        Spot(match self.0.strip_prefix(HOME) {
            Ok(inside) => inside.to_path_buf(),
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
