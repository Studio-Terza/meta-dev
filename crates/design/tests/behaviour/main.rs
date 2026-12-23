#![deny(clippy::wildcard_enum_match_arm)]

use std::fmt::Display;

use cargo_ports::Built;
use console_ports::{Answer, Argument, Exit, Rehearsed, Shown, Variable};
use design::{Cli, Failure};
use failure_derive::Embedded;
use file_ports::{Joint, Location, Size, Text};
use machine::{Answered, Asked, File, Statement};
use test_failure::{Embedded, Failed, Passed};
use timer_ports::{Pause, Timeout, Wall};
use transcript_ports::ProjectSlug;

#[derive(Embedded)]
#[embedded("stories.toml", "stories.txt")]
struct Goldens;

#[derive(strum::Display, Clone, Copy, Debug)]
enum Kept {
    #[strum(to_string = "stories.toml")]
    Stories,
    #[strum(to_string = "stories.txt")]
    Shown,
}

#[derive(Debug, serde::Deserialize)]
struct Stories {
    home: Home,
    story: Vec<Story>,
}

#[derive(Debug, serde::Deserialize)]
struct Home {
    start: Text,
    directory: Location,
    workspace: Location,
    harness: Location,
    agent: Location,
    searched: Text,
    rooted: Vec<Text>,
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

#[derive(strum::Display, Clone, Copy, Debug)]
#[strum(serialize_all = "UPPERCASE")]
enum Named {
    Home,
    Pwd,
    Slug,
    Harness,
    Path,
}

#[derive(derive_more::Display, Debug)]
enum Leaf<'asked> {
    #[display("pause {_0}\n")]
    Paused(Pause),
    #[display("say {_0}\n")]
    Said(&'asked Shown),
    #[display("read {_0}\n")]
    Read(Location),
    #[display("read {_0} from {_1:?}\n")]
    ReadFrom(Location, Size),
    #[display("tail {_0} last {_1:?} within {_2}\n")]
    Tailed(Location, Size, Timeout),
    #[display("stat {_0}\n")]
    Statted(Location),
    #[display("list {_0}\n")]
    Listed(Location),
    #[display("make {_0}\n")]
    Made(Location),
    #[display("lock {_0}\n")]
    Locked(Location),
    #[display("unlock {_0}\n")]
    Unlocked(Location),
    #[display("file {_0}:\n{_1}\n")]
    Filed(Location, &'asked Text),
    #[display("fetch {_0:?}\n")]
    Fetched(&'asked Statement),
    #[display("commit {_0:?}\n")]
    Committed(&'asked Statement),
    #[display("{_0}")]
    Joined(Text),
}

#[derive(derive_more::Display, Debug)]
#[display("{shown}{ended:?} {code:?} {complaint:?}\n{calls}")]
struct Uttered<Ended> {
    shown: Shown,
    ended: Ended,
    code: Exit,
    complaint: Text,
    calls: Text,
}

#[derive(derive_more::Display, Debug)]
#[display("$ {words} < {input}\n{heard}")]
struct Entry<'step, Heard> {
    words: Text,
    input: &'step Text,
    heard: Heard,
}

#[derive(derive_more::Display, Debug)]
#[display("## {name}\n{steps}\n")]
struct Chapter<'story> {
    name: &'story Text,
    steps: Text,
}

impl Home {
    fn heard(&self, step: &Step, at: Wall) -> impl Display {
        let slug = ProjectSlug::from(&self.directory.join(&self.workspace));
        let variables = [
            (Named::Home, Text::told(&self.directory)),
            (Named::Pwd, Text::told(&self.directory)),
            (Named::Slug, Text::told(&slug)),
            (Named::Harness, Text::told(&self.harness)),
            (Named::Path, self.searched.clone()),
        ]
        .map(|(name, value)| Variable { name: Argument::from(&Text::told(&name)), value: Argument::from(&value) });
        let environment = Rehearsed { variables: variables.into_iter().collect(), input: step.input.clone() };
        let spoken = self.rooted.iter().chain(&step.words).map(Argument::from);
        let built = Built::new(step.built.as_ref().and_then(|head| head.as_ref().parse().into_iter().next()));
        let uttered = Cli::new(&environment, built).recorded(spoken, at, &step.heard);
        let leaves = AsRef::<[Asked]>::as_ref(&uttered).iter().cloned().flat_map(Asked::leaves);
        let calls = Joint::Run.joining(leaves.map(|leaf| Text::told(&self.leaf(&leaf))));
        uttered.made(|shown, outcome| {
            let ended = outcome.map_err(|failure: Failure| Text::told(&failure));
            let Answer { code, complaint, .. } = Answer::from(ended.clone().map(|_done| Answer::from(Exit::Clean)));
            Uttered { shown, ended, code, complaint, calls }
        })
    }

    fn leaf<'asked>(&self, asked: &'asked Asked) -> Leaf<'asked> {
        let near = |at: &Location| match at.strip_prefix(&self.directory) {
            Ok(inside) => inside,
            Err(_outside) => at.clone(),
        };
        let placed = |file: &File| file.at(|at| near(&at));
        let shown = |at: &Location| match near(at) {
            agent if agent == self.agent => Location::default(),
            elsewhere => elsewhere,
        };
        match asked {
            Asked::Paused(pause) => Leaf::Paused(*pause),
            Asked::Said(line) => Leaf::Said(line),
            Asked::Read(file) => Leaf::Read(placed(file)),
            Asked::ReadFrom(file, from) => Leaf::ReadFrom(placed(file), *from),
            Asked::Tailed(file, length, bound) => Leaf::Tailed(placed(file), *length, *bound),
            Asked::Statted(file) => Leaf::Statted(placed(file)),
            Asked::Listed(file) => Leaf::Listed(placed(file)),
            Asked::Made(file) => Leaf::Made(placed(file)),
            Asked::Locked(file) => Leaf::Locked(placed(file)),
            Asked::Unlocked(file) => Leaf::Unlocked(placed(file)),
            Asked::Wrote(file, text) | Asked::Appended(file, text) => Leaf::Filed(placed(file), text),
            Asked::Fetched(statement) => Leaf::Fetched(statement),
            Asked::Committed(statements) => Leaf::Joined(Joint::Run.joining(statements.iter().map(Leaf::Committed))),
            Asked::Ran(calls) => Leaf::Joined(Joint::Run.joining(calls.iter().map(|call| call.shown(shown)))),
            Asked::All(_flattened) => Leaf::Joined(Text::default()),
        }
    }
}

impl Story {
    fn shown(&self, home: &Home, at: Wall) -> Chapter<'_> {
        let steps = Joint::Run.joining(self.step.iter().map(|step| Entry {
            words: Joint::Words.joining(&step.words),
            input: &step.input,
            heard: home.heard(step, at),
        }));
        Chapter { name: &self.name, steps }
    }
}

impl From<Kept> for Location {
    fn from(kept: Kept) -> Location {
        Location::from(&Text::told(&kept))
    }
}

#[test]
fn every_story_says_what_its_golden_says() -> Result<Passed, Failed> {
    let goldens = Goldens::tree();
    let Stories { home, story } = goldens.cases(&Location::from(Kept::Stories))?;
    let at = home.start.as_ref().parse()?;
    let shown = story.iter().map(|told| told.shown(&home, at));
    goldens.golden(&Location::from(Kept::Shown)).checked(Joint::Run.joining(shown))
}
