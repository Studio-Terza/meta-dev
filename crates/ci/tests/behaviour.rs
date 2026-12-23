use std::collections::BTreeMap;
use std::ffi::OsString;

use ci::Cli;
use console_ports::{Argument, Exit, Shown};
use dispatch_derive::Built;
use dispatch_ports::{Built, Call, Ran};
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

#[derive(Built)]
#[built("ci")]
struct Ci;

#[derive(Debug, serde::Deserialize)]
struct Fixture {
    case: Vec<Case>,
}

#[derive(Debug, serde::Deserialize)]
struct Case {
    arguments: Vec<Text>,
    #[serde(default)]
    heard: Vec<Answered>,
    code: Count,
    #[serde(default)]
    out: Text,
    #[serde(default)]
    err: Text,
    #[serde(default)]
    written: BTreeMap<Named, Text>,
    #[serde(default)]
    appended: BTreeMap<Named, Text>,
    #[serde(default)]
    ran: Vec<Spoken>,
}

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
    let cases: Fixture = Goldens::tree().cases(&Location::from("cases.toml"))?;
    let start = Wall::now();
    let drifted: Vec<Shown> = cases.case.iter().filter_map(|case| case.drifted(start)).collect();
    Passed::equal(&drifted, &Vec::new())
}

#[test]
fn the_ci_binary_wires_the_real_ports_and_refuses_arguments_it_cannot_read() -> Result<Passed, Failed> {
    let here = Location::from(env!("CARGO_MANIFEST_DIR"));
    let call = Call::new(Text::from("ci"), vec![Text::from("unknown")], here, Timeout::new(60));
    let usage = "usage: ci timed <limits> <stage> [--since <mark>] <program> [<argument>...]\n";
    let refused = match Ci.ran(call)? {
        Ran::Failed(_printed, complained) => complained.as_ref().get(..usage.len()) == Some(usage),
        Ran::Succeeded(_) | Ran::Overdue => false,
    };
    Passed::equal(&refused, &true)
}

impl Case {
    fn drifted(&self, start: Wall) -> Option<Shown> {
        let arguments: Vec<Argument> =
            self.arguments.iter().map(|word| Argument::new(OsString::from(word.to_string()))).collect();
        let Played { asked, ended } = Cli::from_args(&arguments).recorded(start, &self.heard);
        let leaves: Vec<&Asked> = asked
            .iter()
            .flat_map(|ask| match ask {
                Asked::All(each) => each.iter().collect(),
                single => vec![single],
            })
            .collect();
        let filed = |filing: Filing| -> BTreeMap<Named, Text> {
            leaves
                .iter()
                .filter_map(|ask| match (*ask, filing) {
                    (Asked::Wrote(path, text), Filing::Written) | (Asked::Appended(path, text), Filing::Appended) => {
                        Some((path.at(Named), Text::told(text)))
                    }
                    _ => None,
                })
                .collect()
        };
        let [written, appended] = [Filing::Written, Filing::Appended].map(filed);
        let ran: Vec<Spoken> = asked.iter().flat_map(Spoken::all).collect();
        let Some(answer) = ended else {
            return Some(Shown::said(format!("{:?}: unanswered after {asked:?}", self.arguments)));
        };
        let [out, err] = [answer.shown.to_string(), answer.complaint.to_string()];
        let code = answer.code;
        let kept = |expected: &BTreeMap<Named, Text>, seen: &BTreeMap<Named, Text>| {
            expected.iter().all(|(path, text)| seen.get(path) == Some(text))
        };
        let opens = |said: &str, expected: &Text| said.get(..expected.as_ref().len()) == Some(expected.as_ref());
        let held = (code == Exit::Clean) == (self.code == Count::default())
            && opens(&out, &self.out)
            && opens(&err, &self.err)
            && kept(&self.written, &written)
            && kept(&self.appended, &appended)
            && ran.get(..self.ran.len()) == Some(self.ran.as_slice());
        let drift = || {
            let said = format!("{:?}: exit {code:?}\n{out}{err}{written:?}{appended:?}{ran:?}", self.arguments);
            Shown::said(said)
        };
        (!held).then(drift)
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
