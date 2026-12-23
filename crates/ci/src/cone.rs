use std::collections::{BTreeMap, BTreeSet};

use console_ports::{Answer, Exit, Shown};
use file_ports::{Location, Text};
use github_ports::{Annotation, Level, Message, OutputName, OutputValue, StepOutput};
use grammar::lines::{Fields, Lines};
use json_derive::Ours;
use json_ports::Json;
use newtype_derive::{Deserialize, Display, Newtype, Serialize};
use pipeline::{Frontier, Measure, Walk, Walked};

use crate::failure::Failure;
use crate::named::{File, Row};
use crate::transform::{Filing, Outputs, Transform};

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
struct Edges<Node>(BTreeMap<Node, BTreeSet<Node>>);

#[derive(Debug)]
struct Walking<Node> {
    seen: BTreeSet<Node>,
    next: BTreeSet<Node>,
    edges: BTreeMap<Node, BTreeSet<Node>>,
}

impl Transform for Cone {
    type Texts = [Text; 3];

    fn inputs(&self) -> Vec<File> {
        vec![self.base.clone(), self.head.clone(), self.changed.clone()]
    }

    fn judged(&self, [base, head, numstat]: [Text; 3]) -> Result<Outputs, Failure> {
        let reached = Metadata::read(&head)?.reached(&base, &numstat)?;
        let output = Cone::outputs(&reached)?;
        let answer = Answer::from(Exit::Clean).showing(reached.annotation()?);
        Ok(Outputs::new(answer).filing(Filing::Appended, self.output.clone(), output))
    }
}

impl Cone {
    const CRATES: &'static str = "crates";

    pub(crate) fn new([base, head, changed, output]: [File; 4]) -> Cone {
        Cone { base, head, changed, output }
    }

    fn outputs(reached: &Reached) -> Result<Text, Failure> {
        let name = OutputName::try_new(String::from(Cone::CRATES)).map_err(Failure::Unassigned)?;
        Ok(Text::new(Shown::said(StepOutput::new(name, reached.spelled()?)).read().to_owned()))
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
                _ => Err(Failure::Numstat(Row::new(Text::new(line)))),
            })
            .collect::<Result<Vec<Location>, Failure>>()?;
        Ok(paths
            .into_iter()
            .filter_map(|path| {
                let owner = homes
                    .iter()
                    .filter(|(home, _name)| path.strip_prefix(home).is_ok())
                    .max_by_key(|(home, _name)| home.components().count());
                owner.map(|(_home, name)| (*name).clone())
            })
            .collect())
    }

    fn risen(&self, changed: BTreeSet<Crate>) -> BTreeSet<Crate> {
        self.upward().reached(changed)
    }

    fn upward(&self) -> Edges<Crate> {
        let dependents = self.membered().flat_map(|member| {
            member
                .dependencies
                .iter()
                .filter(|dependency| dependency.path.is_some())
                .map(|dependency| (dependency.name.clone(), member.name.clone()))
        });
        Edges(Measure::total(
            dependents.map(|(dependency, dependent)| BTreeMap::from([(dependency, BTreeSet::from([dependent]))])),
        ))
    }

    fn closures(&self) -> BTreeMap<Crate, BTreeSet<Id>> {
        let nodes = self.resolve.nodes.iter().map(|node| (node.id.clone(), node.dependencies.clone()));
        let edges = Edges(nodes.collect());
        self.membered()
            .map(|member| {
                let resolved = edges.reached(BTreeSet::from([member.id.clone()]));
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

impl<Node: Clone + Ord> Edges<Node> {
    fn reached(&self, start: BTreeSet<Node>) -> BTreeSet<Node> {
        Walk::walked(Walking { seen: start.clone(), next: start, edges: self.0.clone() })
    }
}

impl<Node: Clone + Ord> Frontier for Walking<Node> {
    type Reached = BTreeSet<Node>;

    fn stepped(mut self) -> Walked<Walking<Node>, BTreeSet<Node>> {
        let next: BTreeSet<Node> = self.next.iter().filter_map(|item| self.edges.remove(item)).flatten().collect();
        match next.first() {
            Some(_ahead) => {
                let seen = self.seen.joined(next.clone());
                Walked::Going(Walking { seen, next, edges: self.edges })
            }
            None => Walked::Reached(self.seen),
        }
    }
}

impl Reached {
    const EVERY: &'static str = "cone: the base metadata is unread, so every crate is checked";

    fn spelled(&self) -> Result<OutputValue, Failure> {
        let reached: BTreeSet<&Crate> = match self {
            Reached::Every { every, .. } => every.iter().collect(),
            Reached::Crates { changed, depended } => changed.iter().chain(depended.keys()).collect(),
        };
        let spelled = reached.into_iter().map(Crate::to_string).collect::<Vec<String>>().join(" ");
        OutputValue::try_new(spelled).map_err(Failure::Unassigned)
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
