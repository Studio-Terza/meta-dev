use std::ffi::OsString;
use std::io;
use std::process::ExitCode;
use test_failure::Failed;

use console_ports::{Answer, Argument, Environment, Heard, Shown, Variable, Variables};
use design::Cli;
use newtype::Newtype;
use recordings::{Answered, Recordings};
use transcript_ports::ProjectSlug;

const HOME: &str = "/h";
const WORKSPACE: &str = "work";
const HARNESS: &str = "tmp";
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

#[derive(Debug)]
struct Given {
    variables: Variables,
    input: Shown,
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
        let given = named.map(|(name, value)| Variable::new(OsString::from(name), value)).into_iter().collect();
        let environment = Given { variables: given, input: self.input.clone() };
        let rooted = ["--workspace", WORKSPACE, "--harness", HARNESS].map(str::to_owned);
        let words = rooted.into_iter().chain(self.words.iter().map(Shown::to_string));
        let spoken: Vec<Argument> = words.map(|word| Argument::new(OsString::from(word))).collect();
        let recordings = Recordings::new(self.heard.iter().flat_map(Turn::flat).collect());
        let answer = Answer::reported(Cli::parsed(&environment, &spoken).and_then(|cli| cli.told(&recordings)));
        let [mut said, mut complained] = [Vec::new(), Vec::new()];
        let code = answer.written(&mut said, &mut complained);
        let [out, err] = [said, complained].map(String::from_utf8);
        Ok(Shown::said(format_args!("{}{}{code:?}\n{}", out?, err?, recordings.told())))
    }
}

impl Environment for Given {
    fn variables(&self) -> Variables {
        self.variables.clone()
    }

    fn input(&self) -> io::Result<Heard> {
        Ok(Heard::new(self.input.to_string()))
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
    let stories: Stories = test_failure::Cases::read("tests/behaviour/stories.toml")?;
    let shown = stories.story.iter().map(|story| Ok(story.shown()?.to_string())).collect::<Result<String, Failed>>()?;
    test_failure::Golden::read("tests/behaviour/stories.txt")?.checked(shown)
}
