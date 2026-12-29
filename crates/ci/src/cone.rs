use std::collections::{BTreeMap, BTreeSet};
use std::convert::Infallible;
use std::ffi::OsStr;
use std::process::ExitCode;

use console_ports::{Answer, Argument};
use file_ports::{Location, Part};
use github_ports::{Annotation, Level, Message, OutputName, OutputValue, StepOutput};
use grammar::Grammar;
use grammar::lines::{Fields, Lines};
use json_derive::{Foreign, Ours};
use json_ports::Json;
use machine::{Asking, Ended, FileOf, Request, State, Step};
use machine_derive::Asking;
use newtype::{Guarded, Newtype, Wrapping};
use newtype_derive::{Deserialize, Display, Newtype, Serialize};
use pipeline::{Measure, Stepping, Walk};

use crate::failure::Failure;
use crate::named::{Row, Word};
use crate::writing::Writing;

#[derive(Asking, Debug)]
pub(crate) struct Cone {
    #[asks]
    base: FileOf<Before>,
    #[asks]
    head: FileOf<Metadata>,
    #[asks]
    changed: FileOf<Numstat>,
    output: FileOf<StepOutput>,
}

impl From<&Argument> for Crate {
    fn from(argument: &Argument) -> Crate {
        Crate(Word::from(argument).inner().clone())
    }
}

impl TryFrom<&[Argument]> for Cone {
    type Error = Failure;

    fn try_from(given: &[Argument]) -> Result<Cone, Failure> {
        let [base, head, changed, output] = given else { return Err(Failure::Usage) };
        Ok(Cone { base: base.into(), head: head.into(), changed: changed.into(), output: output.into() })
    }
}

#[derive(Foreign, Debug)]
pub(crate) enum Before {
    Known(Metadata),
    Unread(Unread),
}

#[derive(Foreign, Debug)]
pub(crate) struct Numstat(Vec<Location>);

#[derive(Newtype, Deserialize, Serialize, Display, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Crate(String);

#[derive(Newtype, Deserialize, Serialize, Display, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Id(String);

#[derive(Newtype, Display, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Unread(String);

#[derive(Foreign, Debug, serde::Deserialize)]
pub(crate) struct Metadata {
    packages: Vec<Member>,
    workspace_members: BTreeSet<Id>,
    workspace_root: Location,
    resolve: Resolve,
}

#[derive(Debug, serde::Deserialize)]
struct Member {
    id: Id,
    name: Crate,
    manifest_path: Location,
    dependencies: Vec<Dependency>,
}

#[derive(Debug, serde::Deserialize)]
struct Dependency {
    name: Crate,
    path: Option<Location>,
}

#[derive(Debug, serde::Deserialize)]
struct Resolve {
    nodes: Vec<Node>,
}

#[derive(Debug, serde::Deserialize)]
struct Node {
    id: Id,
    dependencies: BTreeSet<Id>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Reached {
    Every { unread: Unread, every: BTreeSet<Crate> },
    Crates { changed: BTreeSet<Crate>, depended: BTreeMap<Crate, BTreeSet<Id>> },
}

#[derive(Ours, Debug, serde::Serialize)]
struct Reaching {
    changed: Vec<Crate>,
    depended: BTreeMap<Crate, Vec<Id>>,
}

#[derive(Debug)]
struct Walking<Walked: Ord> {
    seen: BTreeSet<Walked>,
    next: BTreeSet<Walked>,
    edges: BTreeMap<Walked, BTreeSet<Walked>>,
}

#[derive(Newtype, Clone, Copy, Debug)]
struct Depth(usize);

impl State for Cone {
    type Next = Step<Writing, Result<Answer, Failure>>;

    fn next(self, read: <Self::Asks as Request>::Answer) -> Step<Writing, Result<Answer, Failure>> {
        match self.judged(read) {
            Ok(writing) => Step::Next(writing),
            Err(failure) => Step::Ended(Ended::new(Err(failure))),
        }
    }
}

impl Cone {
    const CRATES: &'static str = "crates";

    fn judged(self, read: <<Cone as Asking>::Asks as Request>::Answer) -> Result<Writing, Failure> {
        let ConeAsks { base, head, changed } = read;
        let (before, metadata, numstat) = (base?, head?, changed?);
        let reached = metadata.reached(before, &numstat);
        let answer = Answer::new(ExitCode::SUCCESS).showing(reached.annotation()?);
        Ok(Writing::answering(answer).appending(self.output.append(&Cone::outputs(&reached)?)?))
    }

    fn outputs(reached: &Reached) -> Result<StepOutput, Failure> {
        let named: Vec<String> = reached.crates().iter().map(|name| name.inner().clone()).collect();
        let value = OutputValue::try_new(named.join(" ")).map_err(Failure::Unassigned)?;
        let name = OutputName::try_new(String::from(Cone::CRATES)).map_err(Failure::Unassigned)?;
        Ok(StepOutput::new(name, value))
    }
}

impl Grammar for Metadata {
    type Unread = Failure;

    fn parsed(text: &str) -> Result<Metadata, Failure> {
        Json::read(text).map_err(Failure::Metadata)
    }
}

impl Grammar for Before {
    type Unread = Infallible;

    fn parsed(text: &str) -> Result<Before, Infallible> {
        Ok(match Metadata::parsed(text) {
            Ok(known) => Before::Known(known),
            Err(failure) => Before::Unread(Unread::new(failure.to_string())),
        })
    }
}

impl Grammar for Numstat {
    type Unread = Failure;

    fn parsed(text: &str) -> Result<Numstat, Failure> {
        let paths = Lines::from(text).into_iter().map(|line| match Fields::from(line.as_str()).as_ref() {
            [_, _, path] => Ok(Location::from(path.as_str())),
            _ => Err(Failure::Numstat(Row::new(line))),
        });
        paths.collect::<Result<_, _>>().map(Numstat)
    }
}

impl Numstat {
    const TESTS: &'static str = "tests";

    pub(crate) fn tested(&self) -> BTreeSet<Location> {
        let tests = Part::Named(OsStr::new(Numstat::TESTS));
        let inside = self.0.iter().filter(|path| path.components().any(|part| part == tests));
        inside.map(|path| path.components().take_while(|part| *part != tests).collect()).collect()
    }
}

impl Metadata {
    pub(crate) fn reached(&self, before: Before, numstat: &Numstat) -> Reached {
        match before {
            Before::Known(known) => {
                Reached::Crates { changed: self.risen(self.owned(numstat)), depended: self.depended(&known) }
            }
            Before::Unread(unread) => Reached::Every { unread, every: self.members() },
        }
    }

    pub(crate) fn members(&self) -> BTreeSet<Crate> {
        self.membered().map(|member| member.name.clone()).collect()
    }

    pub(crate) fn manifests(&self) -> BTreeMap<Location, Crate> {
        self.membered().map(|member| (member.manifest_path.clone(), member.name.clone())).collect()
    }

    pub(crate) fn inside(&self) -> BTreeMap<Crate, Location> {
        self.membered()
            .filter_map(|member| match member.manifest_path.parent()?.strip_prefix(&self.workspace_root) {
                Ok(under) => Some((member.name.clone(), under)),
                Err(_outside) => None,
            })
            .collect()
    }

    fn membered(&self) -> impl Iterator<Item = &Member> {
        self.packages.iter().filter(|member| self.workspace_members.contains(&member.id))
    }

    fn owned(&self, Numstat(paths): &Numstat) -> BTreeSet<Crate> {
        let homes: Vec<(Location, &Crate)> =
            self.membered().filter_map(|member| Some((member.manifest_path.parent()?, &member.name))).collect();
        paths
            .iter()
            .map(|path| self.workspace_root.join(path))
            .filter_map(|path| {
                let owner = homes
                    .iter()
                    .filter(|(home, _name)| path.under(home).is_some())
                    .max_by_key(|(home, _name)| home.components().count());
                owner.map(|(_home, name)| (*name).clone())
            })
            .collect()
    }

    fn risen(&self, changed: BTreeSet<Crate>) -> BTreeSet<Crate> {
        Walking::reached(changed, self.upward())
    }

    fn upward(&self) -> BTreeMap<Crate, BTreeSet<Crate>> {
        let dependents = self.membered().flat_map(|member| {
            member
                .dependencies
                .iter()
                .filter(|dependency| dependency.path.is_some())
                .map(|dependency| (dependency.name.clone(), member.name.clone()))
        });
        Measure::total(
            dependents.map(|(dependency, dependent)| BTreeMap::from([(dependency, BTreeSet::from([dependent]))])),
        )
    }

    fn closures(&self) -> BTreeMap<Crate, BTreeSet<Id>> {
        let edges: BTreeMap<Id, BTreeSet<Id>> =
            self.resolve.nodes.iter().map(|node| (node.id.clone(), node.dependencies.clone())).collect();
        self.membered()
            .map(|member| {
                let resolved = Walking::reached(BTreeSet::from([member.id.clone()]), edges.clone());
                let outside = resolved.into_iter().filter(|id| !self.workspace_members.contains(id)).collect();
                (member.name.clone(), outside)
            })
            .collect()
    }

    fn depended(&self, before: &Metadata) -> BTreeMap<Crate, BTreeSet<Id>> {
        let theirs = before.closures();
        self.closures()
            .into_iter()
            .filter_map(|(name, ours)| match theirs.get(&name) {
                Some(resolved) => {
                    let differing: BTreeSet<Id> = ours.symmetric_difference(resolved).cloned().collect();
                    (!differing.is_empty()).then_some((name, differing))
                }
                None => Some((name, ours)),
            })
            .collect()
    }
}

impl<Walked: Clone + Ord> Walking<Walked> {
    fn reached(start: BTreeSet<Walked>, edges: BTreeMap<Walked, BTreeSet<Walked>>) -> BTreeSet<Walked> {
        let levels: Vec<Depth> = (0..edges.len()).map(Depth).collect();
        Walk::stepped(Walking { seen: start.clone(), next: start, edges }, levels).seen
    }
}

impl<Walked: Clone + Ord> Stepping for Walking<Walked> {
    type Item = Depth;

    fn stepped(mut self, _depth: Depth) -> Walking<Walked> {
        let next: BTreeSet<Walked> = self.next.iter().filter_map(|item| self.edges.remove(item)).flatten().collect();
        let seen = self.seen.joined(next.clone());
        Walking { seen, next, edges: self.edges }
    }
}

impl Reached {
    const EVERY: &'static str = "cone: the base metadata is unread, so every crate is checked";

    pub(crate) fn crates(&self) -> BTreeSet<Crate> {
        match self {
            Reached::Every { every, .. } => every.clone(),
            Reached::Crates { changed, depended } => changed.iter().chain(depended.keys()).cloned().collect(),
        }
    }

    fn annotation(&self) -> Result<Annotation, Failure> {
        let said = match self {
            Reached::Every { unread, .. } => Message::new(format!("{}: {unread}", Reached::EVERY)),
            Reached::Crates { changed, depended } => {
                let reaching = Reaching {
                    changed: changed.iter().cloned().collect(),
                    depended: depended
                        .iter()
                        .map(|(name, ids)| (name.clone(), ids.iter().cloned().collect()))
                        .collect(),
                };
                Message::new(Json::Compact.written(&reaching).map_err(Failure::Unserialized)?)
            }
        };
        Ok(Annotation::new(Level::Notice, said))
    }
}
