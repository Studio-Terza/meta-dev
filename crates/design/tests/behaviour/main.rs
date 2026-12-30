#![deny(clippy::wildcard_enum_match_arm)]

use std::cell::RefCell;
use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt;
use std::process::ExitCode;
use std::time::Duration;
use std::{fmt, io};
use test_failure::{Failed, Passed};

use console_ports::{Argument, Shown, Variable, Variables};
use design::{Built, Cli};
use dispatch_ports::{Call, Ran};
use file_ports::{Bytes, Kind, Location, Size};
use machine::{Answered, Answerer, Exhausted, Recordings, Refusal, Statement, Tailed, Written};
use newtype_derive::{Deserialize, Display, Newtype};
use pipeline::Measure;
use store_ports::Value;
use timer_ports::{Pause, Seconds, Timeout, Wall};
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
struct Recorder {
    heard: Recordings,
    asked: RefCell<Vec<Text>>,
}

#[derive(json_derive::Foreign, Debug, serde::Deserialize)]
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

impl Recorder {
    fn of(heard: &[Turn]) -> Recorder {
        let answers = heard.iter().flat_map(Turn::flat).collect();
        Recorder { heard: Recordings::new(answers), asked: RefCell::default() }
    }

    fn noted(&self, line: impl fmt::Display) {
        self.asked.borrow_mut().joining(vec![Text(format!("{line}\n"))]);
    }

    fn spoken(call: &Call, now: Wall) -> Text {
        let command = call.command();
        let program = command.get_program().to_string_lossy().into_owned();
        let words: Vec<Location> = command.get_args().map(Location::new).collect();
        let joined = |shown: Vec<String>| [program.clone()].into_iter().chain(shown).collect::<Vec<_>>().join(" ");
        let directory = command.get_current_dir().map_or_default(Location::from);
        let unfed = format!(
            "{} in {}",
            joined(words.iter().map(|word| word.display().to_string()).collect()),
            directory.display()
        );
        let told = call.to_string();
        let handed = told.get(unfed.len()..).filter(|fed| !fed.is_empty()).map_or_default(|fed| format!("{fed}\n"));
        let elsewhere = Some(Spot(directory).rooted().0).filter(|place| *place != Location::from(AGENT));
        let place = elsewhere.map_or_default(|place| format!(" in {}", place.display()));
        let shown = joined(words.into_iter().map(|word| Spot(word).to_string()).collect());
        let after = Seconds::from(call.deadline(now).left(now));
        Text(format!("+{after} {shown}{place}{handed}\n"))
    }
}

impl Answerer for Recorder {
    fn ran(&self, calls: Vec<Call>, now: &mut Wall) -> Result<Vec<Result<Ran, Refusal>>, Exhausted> {
        let spoken = calls.iter().map(|call| Recorder::spoken(call, *now));
        self.asked.borrow_mut().joining(spoken.collect());
        self.heard.ran(calls, now)
    }

    fn paused(&self, pause: Pause, now: Wall) -> Result<Wall, Exhausted> {
        self.noted(format_args!("pause {}", Duration::from(pause).as_secs()));
        self.heard.paused(pause, now)
    }

    fn said(&self, line: &Shown, now: Wall) -> Result<Wall, Exhausted> {
        self.noted(format_args!("say {line}"));
        self.heard.said(line, now)
    }

    fn read(&self, file: &Location) -> Result<Result<Bytes, Refusal>, Exhausted> {
        self.noted(format_args!("read {}", Spot(file.clone())));
        self.heard.read(file)
    }

    fn read_from(&self, file: &Location, from: Size) -> Result<Result<Bytes, Refusal>, Exhausted> {
        self.noted(format_args!("read {} from {from}", Spot(file.clone())));
        self.heard.read_from(file, from)
    }

    fn tailed(&self, file: &Location, length: Size, bound: Timeout) -> Result<Result<Tailed, Refusal>, Exhausted> {
        let within = Seconds::from(bound);
        self.noted(format_args!("tail {} last {length} within {within}", Spot(file.clone())));
        self.heard.tailed(file, length, bound)
    }

    fn kind(&self, file: &Location) -> Result<Kind, Exhausted> {
        self.noted(format_args!("stat {}", Spot(file.clone())));
        self.heard.kind(file)
    }

    fn listed(&self, directory: &Location) -> Result<Result<Vec<Location>, Refusal>, Exhausted> {
        self.noted(format_args!("list {}", Spot(directory.clone())));
        self.heard.listed(directory)
    }

    fn made(&self, directory: &Location) -> Result<Result<Written, Refusal>, Exhausted> {
        self.noted(format_args!("make {}", Spot(directory.clone())));
        self.heard.made(directory)
    }

    fn wrote(&self, file: &Location, text: &file_ports::Text) -> Result<Result<Written, Refusal>, Exhausted> {
        self.noted(format_args!("file {}:\n{text}", Spot(file.clone())));
        self.heard.wrote(file, text)
    }

    fn appended(&self, file: &Location, text: &file_ports::Text) -> Result<Result<Written, Refusal>, Exhausted> {
        self.noted(format_args!("file {}:\n{text}", Spot(file.clone())));
        self.heard.appended(file, text)
    }

    fn locked(&self, file: &Location) -> Result<Result<Written, Refusal>, Exhausted> {
        self.noted(format_args!("lock {}", Spot(file.clone())));
        self.heard.locked(file)
    }

    fn unlocked(&self, file: &Location) -> Result<Result<Written, Refusal>, Exhausted> {
        self.noted(format_args!("unlock {}", Spot(file.clone())));
        self.heard.unlocked(file)
    }

    fn fetched(&self, statement: &Statement) -> Result<Result<Vec<Vec<Value>>, Refusal>, Exhausted> {
        self.noted(format_args!("fetch {statement:?}"));
        self.heard.fetched(statement)
    }

    fn committed(&self, statements: &[Statement]) -> Result<Result<store_ports::Written, Refusal>, Exhausted> {
        let committed = statements.iter().map(|statement| Text(format!("commit {statement:?}\n")));
        self.asked.borrow_mut().joining(committed.collect());
        self.heard.committed(statements)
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
        let Ok(slug) = format!("{HOME}/{WORKSPACE}").parse::<ProjectSlug>();
        let named = [
            ("HOME", OsString::from(HOME)),
            ("PWD", OsString::from(HOME)),
            ("SLUG", OsString::from(slug.to_string())),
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
        let recorder = Recorder::of(&step.heard);
        let uttered = Cli::new(&environment, built).recorded(spoken, self.at, &recorder);
        let calls: String = recorder.asked.into_inner().into_iter().map(|line| line.0).collect();
        let said = uttered.to_string();
        let mut complained = Vec::new();
        let code = uttered.answered().written(&mut io::sink(), &mut complained);
        Ok(Text(format!("{said} {code:?} {:?}\n{calls}", String::from_utf8(complained)?)))
    }
}

impl fmt::Display for Spot {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.rooted().0.display())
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
    let home = Home { at: START.parse()? };
    let shown = Story::all()?.iter().map(|story| Ok(story.shown(&home)?.0)).collect::<Result<String, Failed>>()?;
    test_failure::golden!("tests/behaviour/stories.txt").checked(shown)
}

#[test]
fn a_workspace_whose_path_is_not_text_is_refused_before_anything_is_asked() -> Result<ExitCode, Failed> {
    let environment: Variables =
        [Variable::new(OsString::from("HOME"), OsString::from(HOME))].into_iter().collect::<Variables>();
    let unread = OsString::from_vec(vec![b'/', 0xff]);
    let spoken = [OsString::from("--workspace"), unread, OsString::from("reconcile")].map(Argument::new);
    let recorder = Recorder::of(&[]);
    let uttered = Cli::new(&environment, Built::from(None)).recorded(spoken.into_iter(), START.parse()?, &recorder);
    let mut complained = Vec::new();
    let code = uttered.answered().written(&mut io::sink(), &mut complained);
    Passed::all([
        Passed::equal(&code, &ExitCode::FAILURE),
        Passed::equal(&String::from_utf8(complained)?, &String::from("the workspace path is not text\n")),
        Passed::equal(&recorder.asked.into_inner(), &Vec::new()),
    ])
}
