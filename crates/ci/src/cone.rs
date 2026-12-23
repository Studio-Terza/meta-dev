use std::collections::{BTreeMap, BTreeSet};

use console_ports::{Answer, Argument, Exit};
use file_ports::{Joint, Location, Text};
use github_ports::{Annotation, Level, Message, StepOutput};
use json_derive::Ours;
use json_ports::Json;
use newtype_derive::{Deserialize, Display, Newtype, Serialize};
use pipeline::{Edges, Measure};

use crate::failure::Failure;
use crate::named::{Argued, Assigned, File, Unsplit};
use crate::transform::{Filing, Outputs, Transform};

#[derive(Clone, Debug)]
pub struct Cone {
    base: File,
    head: File,
    changed: File,
    output: File,
}

#[derive(Newtype, Deserialize, Serialize, Display, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Crate(Text);

#[derive(Newtype, Deserialize, Serialize, Display, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Id(Text);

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
    Every { unread: Text, every: BTreeSet<Crate> },
    Crates { changed: BTreeSet<Crate>, depended: BTreeMap<Crate, BTreeSet<Id>> },
}

#[derive(Ours, Debug, serde::Serialize)]
struct Reaching {
    changed: Vec<Crate>,
    depended: BTreeMap<Crate, Vec<Id>>,
}

#[derive(derive_more::Display, Debug)]
#[display("cone: the base metadata is unread, so every crate is checked: {_0}")]
struct Unread<'cone>(&'cone Text);

impl Argued for Cone {
    fn argued(given: &[Argument]) -> Option<Cone> {
        let [base, head, changed, output] = given else { return None };
        Some(Cone {
            base: File::from(base),
            head: File::from(head),
            changed: File::from(changed),
            output: File::from(output),
        })
    }
}

impl Transform for Cone {
    fn inputs(&self) -> Vec<File> {
        [&self.base, &self.head, &self.changed].map(File::clone).to_vec()
    }

    fn judged(&self, texts: &[Text]) -> Result<Outputs, Failure> {
        let [base, head, numstat] = texts else { return Err(Failure::Usage) };
        let reached = Metadata::read(head)?.reached(base, numstat)?;
        let answer = Answer::from(Exit::Clean).showing(Annotation::new(Level::Notice, reached.said()?));
        Ok(Outputs::new(answer).filing(Filing::Appended, self.output.clone(), Text::told(&reached.output()?)))
    }
}

impl Metadata {
    pub(crate) fn read(text: &Text) -> Result<Metadata, Failure> {
        Json::read(text).map_err(Failure::Metadata)
    }

    pub(crate) fn reached(&self, base: &Text, numstat: &Text) -> Result<Reached, Failure> {
        let changed = self.risen(&self.owned(numstat)?);
        match Metadata::read(base) {
            Ok(before) => Ok(Reached::Crates { changed, depended: self.depended(&before) }),
            Err(unread) => Ok(Reached::Every { unread: Text::told(&unread), every: self.members() }),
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
        let paths = Unsplit::paths(numstat)?;
        Ok(paths
            .into_iter()
            .filter_map(|below| {
                let path = self.workspace_root.join(below);
                let owner = homes
                    .iter()
                    .filter(|(home, _name)| path.strip_prefix(home).is_ok())
                    .max_by_key(|(home, _name)| home.components().count());
                owner.map(|(_home, name)| (*name).clone())
            })
            .collect())
    }

    fn risen(&self, changed: &BTreeSet<Crate>) -> BTreeSet<Crate> {
        let upward: Edges<Crate, Crate> = Edges::total(self.membered().flat_map(|member| {
            let ours = member.dependencies.iter().filter(|dependency| dependency.path.is_some());
            ours.map(|dependency| Edges::edge(dependency.name.clone(), member.name.clone()))
        }));
        upward.reachable(changed).into_iter().cloned().collect()
    }

    fn closures(&self) -> BTreeMap<Crate, BTreeSet<Id>> {
        let edges: Edges<Id, Id> = Edges::total(self.resolve.nodes.iter().flat_map(|node| {
            node.dependencies.iter().map(|dependency| Edges::edge(node.id.clone(), dependency.clone()))
        }));
        self.membered()
            .map(|member| {
                let resolved = edges.reachable([&member.id]).into_iter();
                let outside = resolved.filter(|id| !self.workspace_members.contains(*id)).cloned().collect();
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

impl Reached {
    fn output(&self) -> Result<StepOutput, Failure> {
        let reached: BTreeSet<&Crate> = match self {
            Reached::Every { every, .. } => every.iter().collect(),
            Reached::Crates { changed, depended } => changed.iter().chain(depended.keys()).collect(),
        };
        StepOutput::told(&Assigned::Crates, &Joint::Words.joining(reached)).map_err(Failure::Unassigned)
    }

    fn said(&self) -> Result<Message, Failure> {
        match self {
            Reached::Every { unread, .. } => Ok(Message::told(&Unread(unread))),
            Reached::Crates { changed, depended } => {
                let reaching = Reaching {
                    changed: changed.iter().cloned().collect(),
                    depended: depended
                        .iter()
                        .map(|(name, ids)| (name.clone(), ids.iter().cloned().collect()))
                        .collect(),
                };
                Json::Compact.written(&reaching).map(|said| Message::told(&said)).map_err(Failure::Unserialized)
            }
        }
    }
}
