use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::iter;
use std::process::ExitCode;

use console_ports::{Answer, Shown};
use file_ports::{Location, Text};
use github_ports::{Annotation, Level, Message, OutputName, OutputValue, StepOutput};
use grammar::lines::{Fields, Lines};
use json_ports::Json;
use machine::{Answerer, Append, Driven, Ended, Next, Played, Read, Refusal, Tape, Written, steps};
use newtype::{Deserialize, Display, Newtype, Wrapping};

use crate::failure::Failure;
use crate::named::{File, Row};

#[derive(Clone, Debug)]
pub struct Cone {
    metadata: File,
    changed: File,
    output: File,
}

#[derive(Newtype, Deserialize, Display, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Crate(String);

#[derive(Debug, serde::Deserialize)]
pub(crate) struct Metadata {
    packages: Vec<Member>,
    workspace_root: Location,
}

#[derive(Debug, serde::Deserialize)]
struct Member {
    name: Crate,
    manifest_path: Location,
    dependencies: Vec<Dependency>,
}

#[derive(Debug, serde::Deserialize)]
struct Dependency {
    name: Crate,
    path: Option<Location>,
}

#[derive(Debug, PartialEq, Eq)]
struct Outside(Location);

#[derive(Debug, PartialEq, Eq)]
enum Reached {
    Every { outside: Outside, every: BTreeSet<Crate> },
    Crates(BTreeSet<Crate>),
}

#[derive(Debug)]
struct Frontier {
    seen: BTreeSet<Crate>,
    next: BTreeSet<Crate>,
}

#[derive(Next, Debug)]
enum Gathered {
    Gathering(Gathering),
    Appending(Appending),
    Ended(Ended<Result<Answer, Failure>>),
}

#[steps]
impl Cone {
    const OUTPUT: &'static str = "packages";
    const CRATES: &'static str = "crates";
    const PACKAGE: &'static str = "-p";
    const EVERY: &'static str = "--workspace";

    pub(crate) fn new([metadata, changed, output]: [File; 3]) -> Cone {
        Cone { metadata, changed, output }
    }

    pub(crate) fn played<A: Answerer>(self, tape: Tape<A>) -> Played<Result<Answer, Failure>> {
        let read = Read(self.metadata.asked());
        Gathering { read, file: self.metadata.clone(), cone: self, metadata: None }.driven(tape)
    }

    fn reached(metadata: &Text, numstat: &Text) -> Result<Reached, Failure> {
        let Metadata { packages, workspace_root } = Metadata::read(metadata)?;
        let homes: Vec<(Location, &Crate)> =
            packages.iter().filter_map(|member| Some((member.manifest_path.parent()?, &member.name))).collect();
        let dependents = packages.iter().flat_map(|member| {
            member
                .dependencies
                .iter()
                .filter(|dependency| dependency.path.is_some())
                .map(|dependency| (&dependency.name, &member.name))
        });
        let upward: BTreeMap<&Crate, BTreeSet<&Crate>> = dependents.fold(
            BTreeMap::new(),
            |mut upward: BTreeMap<&Crate, BTreeSet<&Crate>>, (dependency, dependent)| {
                upward.entry(dependency).or_default().insert(dependent);
                upward
            },
        );
        let paths = Lines::from(numstat.read())
            .into_iter()
            .map(|line| match Fields::from(line.as_str()).as_ref() {
                [_, _, path] => Ok(workspace_root.join(path.as_str())),
                _ => Err(Failure::Numstat(Row::new(line))),
            })
            .collect::<Result<Vec<Location>, Failure>>()?;
        let owned = paths.into_iter().map(|path| {
            let owner = homes
                .iter()
                .filter(|(home, _name)| path.under(home).is_some())
                .max_by_key(|(home, _name)| home.components().count());
            owner.map(|(_home, name)| (*name).clone()).ok_or(Outside(path))
        });
        match owned.collect::<Result<BTreeSet<Crate>, Outside>>() {
            Ok(changed) => {
                let start = Frontier { seen: changed.clone(), next: changed };
                let levels = iter::successors(Some(start), |frontier| {
                    let next: BTreeSet<Crate> = frontier
                        .next
                        .iter()
                        .flat_map(|name| upward.get(name).into_iter().flatten())
                        .filter(|dependent| !frontier.seen.contains(**dependent))
                        .map(|dependent| (*dependent).clone())
                        .collect();
                    let seen = frontier.seen.union(&next).cloned().collect();
                    Some(Frontier { seen, next }).filter(|grown| !grown.next.is_empty())
                });
                Ok(Reached::Crates(levels.last().map_or_default(|frontier| frontier.seen)))
            }
            Err(outside) => {
                let every = packages.iter().map(|member| member.name.clone()).collect();
                Ok(Reached::Every { outside, every })
            }
        }
    }

    fn outputs(reached: &Reached) -> Result<Text, Failure> {
        let (packages, crates): (Vec<String>, &BTreeSet<Crate>) = match reached {
            Reached::Every { every, .. } => (vec![String::from(Cone::EVERY)], every),
            Reached::Crates(crates) => {
                (crates.iter().flat_map(|name| [String::from(Cone::PACKAGE), name.inner().clone()]).collect(), crates)
            }
        };
        let named: Vec<String> = crates.iter().map(|name| name.inner().clone()).collect();
        let shown = [(Cone::OUTPUT, packages), (Cone::CRATES, named)]
            .into_iter()
            .map(|(output, words)| {
                let value = OutputValue::try_new(words.join(" ")).map_err(Failure::Unassigned)?;
                let name = OutputName::try_new(String::from(output)).map_err(Failure::Unassigned)?;
                Ok(Shown::said(StepOutput::new(name, value)).read().to_owned())
            })
            .collect::<Result<Vec<String>, Failure>>()?;
        Ok(Text::new(shown.concat()))
    }

    #[asks(read: Read)]
    fn gathering(file: File, cone: Cone, metadata: Option<Text>, answered: Result<Text, Refusal>) -> Gathered {
        match (answered, metadata) {
            (Err(said), _) => Gathered::Ended(Ended(Err(Failure::Unreadable { path: file, said }))),
            (Ok(text), None) => {
                let read = Read(cone.changed.asked());
                Gathered::Gathering(Gathering { read, file: cone.changed.clone(), cone, metadata: Some(text) })
            }
            (Ok(numstat), Some(described)) => {
                let planned = Cone::reached(&described, &numstat).and_then(|reached| {
                    let output = Cone::outputs(&reached)?;
                    let answer = Answer::new(ExitCode::SUCCESS).showing(reached.annotation());
                    Ok((output, answer))
                });
                match planned {
                    Ok((output, answer)) => {
                        let append = Append(cone.output.asked(), output);
                        Gathered::Appending(Appending { append, cone, answer })
                    }
                    Err(failure) => Gathered::Ended(Ended(Err(failure))),
                }
            }
        }
    }

    #[asks(append: Append)]
    fn appending(cone: Cone, answer: Answer, appended: Result<Written, Refusal>) -> Ended<Result<Answer, Failure>> {
        Ended(appended.map(|Written| answer).map_err(|said| Failure::Unwritable { path: cone.output, said }))
    }
}

impl Metadata {
    pub(crate) fn read(text: &Text) -> Result<Metadata, Failure> {
        Json::read(text.read()).map_err(Failure::Metadata)
    }

    pub(crate) fn members(self) -> BTreeSet<Crate> {
        self.packages.into_iter().map(|member| member.name).collect()
    }

    pub(crate) fn manifests(self) -> BTreeMap<Location, Crate> {
        self.packages.into_iter().map(|member| (member.manifest_path, member.name)).collect()
    }
}

impl Reached {
    fn annotation(&self) -> Annotation {
        Annotation::new(Level::Notice, Message::new(self.to_string()))
    }
}

impl fmt::Display for Reached {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Reached::Every { outside, .. } => {
                write!(formatter, "cone: {} lies outside every crate, so every crate is checked", outside.0.display())
            }
            Reached::Crates(crates) => {
                let named: Vec<String> = crates.iter().map(ToString::to_string).collect();
                write!(formatter, "cone: {} crates reached: {}", crates.len(), named.join(", "))
            }
        }
    }
}
