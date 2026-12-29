#![deny(clippy::wildcard_enum_match_arm)]

use std::cell::RefCell;
use std::ffi::{OsStr, OsString};
use std::io;
use std::process::ExitCode;
use std::slice::Iter;
use std::time::Duration;
use test_failure::Failed;

use console_ports::{Argument, Variable, Variables};
use design::{Built, Cli};
use file_ports::Location;
use machine::{Answered, Answerer, Asked, Exhausted};
use newtype::Wrapping;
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

#[derive(Debug, serde::Deserialize)]
#[serde(untagged)]
enum Turn {
    Many {
        #[serde(rename = "All")]
        all: Vec<Turn>,
    },
    One(Answered),
}

#[derive(Debug)]
struct Recorder<'step> {
    heard: RefCell<Iter<'step, Turn>>,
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
    heard: Vec<Turn>,
    #[serde(default)]
    built: Option<Text>,
}

#[derive(Debug)]
struct Home {
    at: Wall,
}

impl Answerer for Recorder<'_> {
    fn answered(&self, asked: &[Asked], _now: Wall) -> Result<Vec<Answered>, Exhausted> {
        self.asked.borrow_mut().joining(asked.to_vec());
        self.heard.borrow_mut().next().map(Turn::flat).ok_or(Exhausted)
    }
}

impl Turn {
    fn flat(&self) -> Vec<Answered> {
        match self {
            Turn::Many { all } => all.iter().flat_map(Turn::flat).collect(),
            Turn::One(answered) => vec![answered.clone()],
        }
    }
}

impl Home {
    fn heard(&self, step: &Step) -> Result<Text, Failed> {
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
            .hearing(step.input.0.clone());
        let rooted = ["--workspace", WORKSPACE, "--harness", HARNESS].map(str::to_owned);
        let spoken = rooted
            .into_iter()
            .chain(step.words.iter().map(|word| word.0.clone()))
            .map(|word| Argument::new(OsString::from(word)));
        let built = Built::from(step.built.as_ref().map(|head| head.0.parse()));
        let recorder = Recorder { heard: RefCell::new(step.heard.iter()), asked: RefCell::default() };
        let uttered = Cli::new(&environment, built).recorded(spoken, self.at, &recorder);
        let calls: String = recorder.asked.into_inner().iter().map(|asked| self.leaf(asked).0).collect();
        let said = uttered.to_string();
        let mut complained = Vec::new();
        let code = uttered.answered().written(&mut io::sink(), &mut complained);
        Ok(Text(format!("{said} {code:?} {:?}\n{calls}", String::from_utf8(complained)?)))
    }

    fn leaf(&self, asked: &Asked) -> Text {
        let rooted = |file: &Location| Spot(file.clone()).rooted().0.display().to_string();
        Text(match asked {
            Asked::Paused(pause) => format!("pause {}\n", pause.inner()),
            Asked::Said(line) => format!("say {}\n", line.read()),
            Asked::Read(file) => format!("read {}\n", rooted(file)),
            Asked::ReadFrom(file, from) => format!("read {} from {}\n", rooted(file), from.inner()),
            Asked::Tailed(file, length, bound) => {
                format!("tail {} last {} within {}\n", rooted(file), length.inner(), bound.inner())
            }
            Asked::Statted(file) => format!("stat {}\n", rooted(file)),
            Asked::Listed(root) => format!("list {}\n", rooted(&Location::from(root))),
            Asked::Made(file) => format!("make {}\n", rooted(file)),
            Asked::Locked(file) => format!("lock {}\n", rooted(file)),
            Asked::Unlocked(file) => format!("unlock {}\n", rooted(file)),
            Asked::Wrote(file, text) | Asked::Appended(file, text) => format!("file {}:\n{text}\n", rooted(file)),
            Asked::Fetched(statement) => format!("fetch {statement:?}\n"),
            Asked::Committed(statements) => {
                statements.iter().map(|statement| format!("commit {statement:?}\n")).collect::<Vec<String>>().concat()
            }
            Asked::Ran(calls) => calls
                .iter()
                .map(|call| {
                    let command = call.command();
                    let program = command.get_program().to_string_lossy().into_owned();
                    let words =
                        command.get_args().map(|word| Spot(Location::new(word)).rooted().0.display().to_string());
                    let spoken = [program].into_iter().chain(words);
                    let shown = command.get_current_dir().map(|directory| Spot(Location::from(directory)).rooted().0);
                    let elsewhere = shown.filter(|directory| *directory != Location::from(AGENT));
                    let place = elsewhere.map_or_else(String::new, |directory| format!(" in {}", directory.display()));
                    let fed = call.input().map_or_else(String::new, |prompt| format!(" fed:\n{prompt}\n"));
                    let after = Duration::from(call.deadline(self.at).left(self.at)).as_secs();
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

    fn shown(&self, home: &Home) -> Result<Text, Failed> {
        let stepped = self.step.iter().map(|step| {
            let words: Vec<&str> = step.words.iter().map(|word| word.0.as_str()).collect();
            Ok(format!("$ {} < {}\n{}", words.join(" "), step.input, home.heard(step)?))
        });
        Ok(Text(format!("## {}\n{}\n", self.name, stepped.collect::<Result<String, Failed>>()?)))
    }
}

#[test]
fn every_story_says_what_its_golden_says() -> Result<ExitCode, Failed> {
    let home = Home { at: Wall::read(START).ok_or("the stories' start is not a time")? };
    let shown = Story::all()?.iter().map(|story| Ok(story.shown(&home)?.0)).collect::<Result<String, Failed>>()?;
    test_failure::golden!("tests/behaviour/stories.txt").checked(shown)
}
