use std::ffi::OsString;
use std::io;
use std::os::unix::ffi::OsStringExt;
use std::process::ExitCode;
use test_failure::{Failed, Passed};

use console_ports::{Argument, Shown, Variable, Variables};
use design::Cli;
use machine::{Answered, Recordings};
use transcript_ports::ProjectSlug;

const HOME: &str = "/h";
const WORKSPACE: &str = "work";
const HARNESS: &str = "tmp";
const START: &str = "2026-12-02T00:00:00Z";
const SEARCHED: &str = "/h/.cargo/bin:/usr/bin";

#[derive(Debug, serde::Deserialize)]
#[serde(untagged)]
enum Turn {
    Many {
        #[serde(rename = "All")]
        all: Vec<Turn>,
    },
    One(Answered),
}

#[derive(json_derive::Foreign, Debug, serde::Deserialize)]
struct Stories {
    story: Vec<Story>,
}

#[derive(Debug, serde::Deserialize)]
struct Story {
    name: Shown,
    step: Vec<Step>,
}

#[derive(Debug, serde::Deserialize)]
struct Step {
    words: Vec<Shown>,
    #[serde(default)]
    input: Shown,
    #[serde(default)]
    heard: Vec<Turn>,
}

impl Turn {
    fn flat(&self) -> Vec<Answered> {
        match self {
            Turn::Many { all } => all.iter().flat_map(Turn::flat).collect(),
            Turn::One(answered) => vec![answered.clone()],
        }
    }
}

impl Step {
    fn told(&self) -> Result<Shown, Failed> {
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
            .hearing(self.input.to_string());
        let rooted = ["--workspace", WORKSPACE, "--harness", HARNESS].map(str::to_owned);
        let spoken = rooted
            .into_iter()
            .chain(self.words.iter().map(Shown::to_string))
            .map(|word| Argument::new(OsString::from(word)));
        let recordings = Recordings::new(self.heard.iter().flat_map(Turn::flat).collect());
        let uttered = Cli::new(&environment).recorded(spoken, START.parse()?, &recordings);
        let said = uttered.to_string();
        let mut complained = Vec::new();
        let code = uttered.answered().written(&mut io::sink(), &mut complained);
        Ok(Shown::said(format_args!("{said} {code:?} {:?}\n{}", String::from_utf8(complained)?, recordings.told())))
    }
}

impl Story {
    fn shown(&self) -> Result<Shown, Failed> {
        let stepped = self.step.iter().map(|step| {
            let words: Vec<String> = step.words.iter().map(Shown::to_string).collect();
            Ok(format!("$ {} < {}\n{}", words.join(" "), step.input, step.told()?))
        });
        Ok(Shown::said(format_args!("## {}\n{}\n", self.name, stepped.collect::<Result<String, Failed>>()?)))
    }
}

#[test]
fn every_story_says_what_its_golden_says() -> Result<ExitCode, Failed> {
    let stories: Stories = test_failure::cases!("tests/behaviour/stories.toml")?;
    let shown = stories.story.iter().map(|story| Ok(story.shown()?.to_string())).collect::<Result<String, Failed>>()?;
    test_failure::golden!("tests/behaviour/stories.txt").checked(shown)
}

#[test]
fn a_workspace_whose_path_is_not_text_is_refused_before_anything_is_asked() -> Result<ExitCode, Failed> {
    let environment: Variables =
        [Variable::new(OsString::from("HOME"), OsString::from(HOME))].into_iter().collect::<Variables>();
    let unread = OsString::from_vec(vec![b'/', 0xff]);
    let spoken = [OsString::from("--workspace"), unread, OsString::from("ledger")].map(Argument::new);
    let recordings = Recordings::new(Vec::new());
    let uttered = Cli::new(&environment).recorded(spoken.into_iter(), START.parse()?, &recordings);
    let mut complained = Vec::new();
    let code = uttered.answered().written(&mut io::sink(), &mut complained);
    Passed::all([
        Passed::equal(&code, &ExitCode::FAILURE),
        Passed::equal(&String::from_utf8(complained)?, &String::from("the workspace path is not text\n")),
        Passed::equal(&recordings.told(), &Shown::default()),
    ])
}
