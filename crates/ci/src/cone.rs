use std::collections::{BTreeMap, BTreeSet};
use std::iter;
use std::process::ExitCode;

use console_ports::{Answer, Shown};
use derive::Ours;
use file_ports::{Location, Text};
use github_ports::{Annotation, Level, Message, OutputName, OutputValue, StepOutput};
use grammar::lines::{Fields, Lines};
use json_ports::Json;
use machine::{Answerer, Append, Driven, Ended, Played, Read, Refusal, State, Step, Tape, Written};
use newtype::{Deserialize, Display, Newtype, Serialize, Wrapping};

use crate::failure::Failure;
use crate::named::{File, Row};

#[derive(Clone, Debug)]
pub struct Cone {
    base: File,
    head: File,
    changed: File,
    output: File,
}

#[derive(Newtype, Deserialize, Serialize, Display, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Crate(String);

#[derive(Newtype, Deserialize, Serialize, Display, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Id(String);

#[derive(Newtype, Display, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Unread(String);

#[derive(Debug, serde::Deserialize)]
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
struct Frontier<Walked: Ord> {
    seen: BTreeSet<Walked>,
    next: BTreeSet<Walked>,
}

#[derive(State, Debug)]
#[state(Next = Step<Appending, Result<Answer, Failure>>, by = Cone::reading)]
struct Reading {
    #[asks]
    reads: Vec<Read>,
    cone: Cone,
}

#[derive(State, Debug)]
#[state(Next = Ended<Result<Answer, Failure>>, by = Cone::appending)]
struct Appending {
    #[asks]
    append: Append,
    cone: Cone,
    answer: Answer,
}

impl Cone {
    const CRATES: &'static str = "crates";

    pub(crate) fn new([base, head, changed, output]: [File; 4]) -> Cone {
        Cone { base, head, changed, output }
    }

    pub(crate) fn played<A: Answerer>(self, tape: Tape<A>) -> Played<Result<Answer, Failure>> {
        Reading { reads: File::reads(&self.inputs()), cone: self }.driven(tape)
    }

    fn inputs(&self) -> [File; 3] {
        [self.base.clone(), self.head.clone(), self.changed.clone()]
    }

    fn outputs(reached: &Reached) -> Result<Text, Failure> {
        let named: Vec<String> = reached.crates().into_iter().map(Crate::into_inner).collect();
        let value = OutputValue::try_new(named.join(" ")).map_err(Failure::Unassigned)?;
        let name = OutputName::try_new(String::from(Cone::CRATES)).map_err(Failure::Unassigned)?;
        Ok(Text::new(Shown::said(StepOutput::new(name, value)).read().to_owned()))
    }

    fn reading(state: Reading, read: Vec<Result<Text, Refusal>>) -> Step<Appending, Result<Answer, Failure>> {
        let Reading { cone, .. } = state;
        let planned = File::texts(cone.inputs(), read).and_then(|[base, head, numstat]: [Text; 3]| {
            let reached = Metadata::read(&head)?.reached(&base, &numstat)?;
            let output = Cone::outputs(&reached)?;
            let answer = Answer::new(ExitCode::SUCCESS).showing(reached.annotation()?);
            Ok((output, answer))
        });
        match planned {
            Ok((output, answer)) => {
                let append = Append(cone.output.asked(), output);
                Step::Next(Appending { append, cone, answer })
            }
            Err(failure) => Step::Ended(Ended(Err(failure))),
        }
    }

    fn appending(state: Appending, appended: Result<Written, Refusal>) -> Ended<Result<Answer, Failure>> {
        let Appending { cone, answer, .. } = state;
        Ended(appended.map(|Written| answer).map_err(|said| Failure::Unwritable { path: cone.output, said }))
    }
}

impl Metadata {
    pub(crate) fn read(text: &Text) -> Result<Metadata, Failure> {
        Json::read(text.read()).map_err(Failure::Metadata)
    }

    pub(crate) fn reached(&self, base: &Text, numstat: &Text) -> Result<Reached, Failure> {
        let changed = self.risen(self.owned(numstat)?);
        match Metadata::read(base) {
            Ok(before) => Ok(Reached::Crates { changed, depended: self.depended(&before) }),
            Err(unread) => Ok(Reached::Every { unread: Unread::new(unread.to_string()), every: self.members() }),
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

    fn owned(&self, numstat: &Text) -> Result<BTreeSet<Crate>, Failure> {
        let homes: Vec<(Location, &Crate)> =
            self.membered().filter_map(|member| Some((member.manifest_path.parent()?, &member.name))).collect();
        let paths = Lines::from(numstat.read())
            .into_iter()
            .map(|line| match Fields::from(line.as_str()).as_ref() {
                [_, _, path] => Ok(self.workspace_root.join(path.as_str())),
                _ => Err(Failure::Numstat(Row::new(line))),
            })
            .collect::<Result<Vec<Location>, Failure>>()?;
        Ok(paths
            .into_iter()
            .filter_map(|path| {
                let owner = homes
                    .iter()
                    .filter(|(home, _name)| path.under(home).is_some())
                    .max_by_key(|(home, _name)| home.components().count());
                owner.map(|(_home, name)| (*name).clone())
            })
            .collect())
    }

    fn risen(&self, changed: BTreeSet<Crate>) -> BTreeSet<Crate> {
        let upward = self.upward();
        Frontier::reached(changed, |name| upward.get(name).cloned().unwrap_or_default())
    }

    fn upward(&self) -> BTreeMap<Crate, BTreeSet<Crate>> {
        let dependents = self.membered().flat_map(|member| {
            member
                .dependencies
                .iter()
                .filter(|dependency| dependency.path.is_some())
                .map(|dependency| (dependency.name.clone(), member.name.clone()))
        });
        dependents.fold(BTreeMap::new(), |mut upward: BTreeMap<Crate, BTreeSet<Crate>>, (dependency, dependent)| {
            upward.entry(dependency).or_default().insert(dependent);
            upward
        })
    }

    fn closures(&self) -> BTreeMap<Crate, BTreeSet<Id>> {
        let edges: BTreeMap<&Id, &BTreeSet<Id>> =
            self.resolve.nodes.iter().map(|node| (&node.id, &node.dependencies)).collect();
        self.membered()
            .map(|member| {
                let resolved = Frontier::reached(BTreeSet::from([member.id.clone()]), |id| {
                    edges.get(id).into_iter().flat_map(|dependencies| dependencies.iter().cloned()).collect()
                });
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

impl<Walked: Clone + Ord> Frontier<Walked> {
    fn reached(start: BTreeSet<Walked>, step: impl Fn(&Walked) -> BTreeSet<Walked>) -> BTreeSet<Walked> {
        let first = Frontier { seen: start.clone(), next: start };
        let levels = iter::successors(Some(first), |frontier| {
            let next: BTreeSet<Walked> =
                frontier.next.iter().flat_map(&step).filter(|item| !frontier.seen.contains(item)).collect();
            let seen = frontier.seen.union(&next).cloned().collect();
            Some(Frontier { seen, next }).filter(|grown| !grown.next.is_empty())
        });
        levels.last().map_or_default(|frontier| frontier.seen)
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
