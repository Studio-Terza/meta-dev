use std::collections::BTreeMap;

use ci::Cli;
use console_ports::{Argument, Exit};
use dispatch_derive::Built;
use dispatch_ports::{Built, Call, Lasting, Ran};
use failure_derive::Embedded;
use file_ports::{Location, Text};
use machine::{Answered, Asked, Played};
use newtype_derive::{Deserialize, Newtype};
use number_ports::Count;
use test_failure::{Embedded, Failed, Passed};
use timer_ports::{Timeout, Wall};

#[derive(Embedded)]
#[embedded("cases.toml")]
struct Goldens;

#[derive(strum::Display, Clone, Copy, Debug)]
enum Kept {
    #[strum(to_string = "cases.toml")]
    Cases,
}

#[derive(Built)]
#[built("ci")]
struct Ci;

#[derive(Debug, serde::Deserialize)]
struct Fixture {
    refused: Refused,
    case: Vec<Case>,
}

#[derive(Debug, serde::Deserialize)]
struct Refused {
    arguments: Vec<Text>,
    directory: Location,
    timeout: Timeout,
    err: Opening,
}

#[derive(Debug, serde::Deserialize)]
struct Case {
    arguments: Vec<Text>,
    #[serde(default)]
    heard: Vec<Answered>,
    code: Count,
    #[serde(default)]
    out: Opening,
    #[serde(default)]
    err: Opening,
    #[serde(default)]
    written: BTreeMap<Named, Text>,
    #[serde(default)]
    appended: BTreeMap<Named, Text>,
    #[serde(default)]
    ran: Vec<Spoken>,
}

#[derive(Newtype, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
struct Opening(Text);

#[derive(Newtype, Deserialize, Clone, Debug, PartialEq, Eq)]
struct Spoken(Vec<Text>);

#[derive(Newtype, Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Named(Location);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Filing {
    Written,
    Appended,
}

#[test]
fn every_case_exits_prints_and_writes_as_expected() -> Result<Passed, Failed> {
    let cases: Fixture = Goldens::tree().cases(&Location::from(Kept::Cases))?;
    let start = Wall::now();
    Passed::all(cases.case.iter().map(|case| case.held(start)))
}

#[test]
fn the_ci_binary_wires_the_real_ports_and_refuses_arguments_it_cannot_read() -> Result<Passed, Failed> {
    let Fixture { refused, .. } = Goldens::tree().cases(&Location::from(Kept::Cases))?;
    let lasting = Lasting::Within(refused.timeout);
    let complained = match Ci.ran(Call::new(Ci::built(), refused.arguments, refused.directory, lasting))? {
        Ran::Failed(_printed, complained) => complained,
        Ran::Succeeded(_) | Ran::Overdue => Text::default(),
    };
    refused.err.opens(&complained)
}

impl From<Kept> for Location {
    fn from(kept: Kept) -> Location {
        Location::from(&Text::told(&kept))
    }
}

impl Opening {
    fn opens(&self, said: &Text) -> Result<Passed, Failed> {
        let opening = self.0.as_ref();
        Passed::found(said.as_ref().get(..opening.len()).filter(|start| *start == opening))
            .or_else(|_unopened| Passed::equal(said, &self.0))
    }
}

impl Case {
    fn held(&self, start: Wall) -> Result<Passed, Failed> {
        let arguments: Vec<Argument> = self.arguments.iter().map(Argument::from).collect();
        let Played { asked, ended } = Cli::from_args(&arguments).recorded(start, &self.heard);
        let ran: Vec<Spoken> = asked.iter().flat_map(Spoken::all).collect();
        let expected = if self.code == Count::default() { Exit::Clean } else { Exit::Failed };
        let code = ended.as_ref().map(|answer| answer.code);
        let [out, err] = ended.map_or_default(|answer| [Text::told(&answer.shown), Text::told(&answer.complaint)]);
        Passed::all([
            Passed::equal(&(&self.arguments, code), &(&self.arguments, Some(expected))),
            self.out.opens(&out),
            self.err.opens(&err),
            Passed::equal(&Filing::Written.kept(&asked, &self.written), &self.written),
            Passed::equal(&Filing::Appended.kept(&asked, &self.appended), &self.appended),
            Passed::equal(&ran.get(..self.ran.len()), &Some(self.ran.as_slice())),
        ])
    }
}

impl Filing {
    fn kept(self, asked: &[Asked], expected: &BTreeMap<Named, Text>) -> BTreeMap<Named, Text> {
        let filed = asked.iter().flat_map(|ask| match ask {
            Asked::All(each) => each.iter().collect(),
            single => vec![single],
        });
        let seen = filed.filter_map(|ask| match (ask, self) {
            (Asked::Wrote(path, text), Filing::Written) | (Asked::Appended(path, text), Filing::Appended) => {
                Some((path.at(Named), Text::told(text)))
            }
            _unfiled => None,
        });
        seen.filter(|(path, _text)| expected.contains_key(path)).collect()
    }
}

impl Spoken {
    fn all(ask: &Asked) -> Vec<Spoken> {
        match ask {
            Asked::Ran(calls) => calls.iter().map(Spoken::said).collect(),
            Asked::All(asks) => asks.iter().flat_map(Spoken::all).collect(),
            _ => Vec::new(),
        }
    }

    fn said(call: &Call) -> Spoken {
        Spoken::new(vec![Text::told(&call.shown(Location::clone))])
    }
}
