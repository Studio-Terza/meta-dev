use std::collections::{BTreeMap, BTreeSet};
use std::convert::Infallible;
use std::ffi::OsStr;
use std::fmt;
use std::str::FromStr;

use console_ports::{Answer, Argument, Code};
use file_ports::{Location, Part};
use github_ports::{Annotation, Level, Message, StepOutput};
use grammar::Whole;
use grammar::lines::Lines;
use json_derive::{Foreign, Ours};
use json_ports::{Format, Json};
use logos::Logos;
use machine::{Ended, FileOf, Request, State, Step};
use machine_derive::Asking;
use newtype::Newtype;
use newtype_derive::{Deserialize, Display, Newtype, Serialize};
use pipeline::{Measure, Stepping, Walk};

use crate::failure::Failure;
use crate::named::Row;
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
        Crate(argument.to_string())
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

#[derive(Debug)]
struct Churned(Location);

#[derive(Logos, Clone, Debug, PartialEq, Eq)]
enum Cell {
    #[regex("[^\t]*\t")]
    Count,
    #[regex("[^\t]+", |path| Location::from(path.slice()))]
    Path(Location),
}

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
    Crates { changed: BTreeSet<Crate>, depended: Resolved },
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Resolved(BTreeMap<Crate, BTreeSet<Id>>);

#[derive(Debug)]
pub(crate) struct Changed<'cone> {
    tested: BTreeSet<Location>,
    depended: BTreeMap<Crate, Location>,
    cone: &'cone Reached,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Touch {
    Touched,
    Untouched,
}

#[derive(Newtype, Serialize, Clone, Debug)]
struct Tested(String);

#[derive(Ours, Debug, serde::Serialize)]
struct Picked {
    tested: Vec<Tested>,
    depended: Vec<Crate>,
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

#[derive(Clone, Copy, Debug)]
struct Reach;

impl State for Cone {
    type Next = Step<Writing, Result<Answer, Failure>>;

    fn next(self, read: Self::Answer) -> Step<Writing, Result<Answer, Failure>> {
        match self.judged(read) {
            Ok(writing) => Step::Next(writing),
            Err(failure) => Step::Ended(Ended::new(Err(failure))),
        }
    }
}

impl Cone {
    const CRATES: &'static str = "crates";

    fn judged(self, read: <Cone as Request>::Answer) -> Result<Writing, Failure> {
        let ConeAsks { base, head, changed } = read;
        let (before, metadata, numstat) = (base?, head?, changed?);
        let reached = metadata.reached(before, &numstat);
        let answer = Answer::new(Code::Passed).showing(reached.annotation()?);
        Ok(Writing::answering(answer).appending(self.output.append(&Cone::outputs(&reached)?)?))
    }

    fn outputs(reached: &Reached) -> Result<StepOutput, Failure> {
        let value = reached.to_string().parse().map_err(Failure::Unassigned)?;
        let name = Cone::CRATES.parse().map_err(Failure::Unassigned)?;
        Ok(StepOutput::new(name, value))
    }
}

impl FromStr for Metadata {
    type Err = Failure;

    fn from_str(text: &str) -> Result<Metadata, Failure> {
        let read: Metadata = Json::read(text).map_err(Failure::Metadata)?;
        let Metadata { packages, workspace_members, .. } = read;
        let members = packages.into_iter().filter(|member| workspace_members.contains(&member.id)).collect();
        Ok(Metadata { packages: members, workspace_members, ..read })
    }
}

impl FromStr for Before {
    type Err = Infallible;

    fn from_str(text: &str) -> Result<Before, Infallible> {
        Ok(match text.parse() {
            Ok(known) => Before::Known(known),
            Err(failure) => Before::Unread(Unread::new(failure.to_string())),
        })
    }
}

impl FromStr for Churned {
    type Err = Failure;

    fn from_str(line: &str) -> Result<Churned, Failure> {
        match Whole::lexed(line).and_then(Whole::exactly) {
            Some([Cell::Count, Cell::Count, Cell::Path(path)]) => Ok(Churned(path)),
            Some(_) | None => Err(Failure::Numstat(Row::new(line.to_owned()))),
        }
    }
}

impl FromStr for Numstat {
    type Err = Failure;

    fn from_str(text: &str) -> Result<Numstat, Failure> {
        let rows = text.parse::<Lines<Churned>>()?;
        Ok(Numstat(rows.into_iter().map(|Churned(path)| path).collect()))
    }
}

impl<'cone> Changed<'cone> {
    const TESTS: &'static str = "tests";

    pub(crate) fn of(numstat: &Numstat, metadata: &Metadata, cone: &'cone Reached) -> Changed<'cone> {
        let tests = Part::Named(OsStr::new(Changed::TESTS));
        let inside = numstat.0.iter().filter(|path| path.components().any(|part| part == tests));
        let tested = inside.map(|path| path.components().take_while(|part| *part != tests).collect()).collect();
        let depended = match cone {
            Reached::Every { .. } => BTreeMap::new(),
            Reached::Crates { depended: Resolved(depended), .. } => metadata
                .packages
                .iter()
                .filter(|member| depended.contains_key(&member.name))
                .filter_map(|member| match member.manifest_path.parent()?.strip_prefix(&metadata.workspace_root) {
                    Ok(under) => Some((member.name.clone(), under)),
                    Err(_outside) => None,
                })
                .collect(),
        };
        Changed { tested, depended, cone }
    }
}

impl Changed<'_> {
    const UNREAD: &'static str = "mutants: the base metadata is unread, so every one reruns";

    pub(crate) fn touch(&self, file: &Location) -> Touch {
        match self.cone {
            Reached::Every { .. } => Touch::Touched,
            Reached::Crates { .. } => {
                let roots: Vec<&Location> = self.tested.iter().chain(self.depended.values()).collect();
                let holds = |root: &&Location| file.under(root).is_some();
                if roots.iter().any(holds) { Touch::Touched } else { Touch::Untouched }
            }
        }
    }

    pub(crate) fn said(&self) -> Result<Message, Failure> {
        match self.cone {
            Reached::Every { unread, .. } => Ok(Message::new(format!("{}: {unread}", Changed::UNREAD))),
            Reached::Crates { .. } => {
                let tested = self.tested.iter().map(|root| Tested(root.display().to_string())).collect();
                let picked = Picked { tested, depended: self.depended.keys().cloned().collect() };
                Json::Compact.written(&picked).map(Message::new).map_err(Failure::Unserialized)
            }
        }
    }
}

impl Resolved {
    fn since(self, before: &Resolved) -> Resolved {
        let changed = self.0.into_iter().filter_map(|(name, ours)| match before.0.get(&name) {
            Some(resolved) => {
                let differing: BTreeSet<Id> = ours.symmetric_difference(resolved).cloned().collect();
                (!differing.is_empty()).then_some((name, differing))
            }
            None => Some((name, ours)),
        });
        Resolved(changed.collect())
    }
}

impl Metadata {
    pub(crate) fn reached(&self, before: Before, numstat: &Numstat) -> Reached {
        match before {
            Before::Known(known) => {
                let depended = self.resolved().since(&known.resolved());
                Reached::Crates { changed: self.risen(self.owned(numstat)), depended }
            }
            Before::Unread(unread) => Reached::Every { unread, every: self.members() },
        }
    }

    pub(crate) fn members(&self) -> BTreeSet<Crate> {
        self.packages.iter().map(|member| member.name.clone()).collect()
    }

    pub(crate) fn named(&self, manifest: &Location) -> Option<Crate> {
        self.packages.iter().find(|member| member.manifest_path == *manifest).map(|member| member.name.clone())
    }

    fn owned(&self, Numstat(paths): &Numstat) -> BTreeSet<Crate> {
        let homes: Vec<(Location, &Crate)> =
            self.packages.iter().filter_map(|member| Some((member.manifest_path.parent()?, &member.name))).collect();
        paths
            .iter()
            .map(|path| self.workspace_root.join(path.clone()))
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
        let dependents = self.packages.iter().flat_map(|member| {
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

    fn resolved(&self) -> Resolved {
        let edges: BTreeMap<Id, BTreeSet<Id>> =
            self.resolve.nodes.iter().map(|node| (node.id.clone(), node.dependencies.clone())).collect();
        let closures = self.packages.iter().map(|member| {
            let reached = Walking::reached(BTreeSet::from([member.id.clone()]), edges.clone());
            let outside = reached.into_iter().filter(|id| !self.workspace_members.contains(id)).collect();
            (member.name.clone(), outside)
        });
        Resolved(closures.collect())
    }
}

impl<Walked: Clone + Ord> Walking<Walked> {
    fn reached(start: BTreeSet<Walked>, edges: BTreeMap<Walked, BTreeSet<Walked>>) -> BTreeSet<Walked> {
        let levels = vec![Reach; edges.len()];
        Walk::stepped(Walking { seen: start.clone(), next: start, edges }, levels).seen
    }
}

impl<Walked: Clone + Ord> Stepping for Walking<Walked> {
    type Item = Reach;

    fn stepped(mut self, _once: Reach) -> Walking<Walked> {
        let next: BTreeSet<Walked> = self.next.iter().filter_map(|item| self.edges.remove(item)).flatten().collect();
        let seen = self.seen.joined(next.clone());
        Walking { seen, next, edges: self.edges }
    }
}

impl fmt::Display for Reached {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let crates: BTreeSet<&Crate> = match self {
            Reached::Every { every, .. } => every.iter().collect(),
            Reached::Crates { changed, depended: Resolved(depended) } => {
                changed.iter().chain(depended.keys()).collect()
            }
        };
        formatter.write_str(&crates.into_iter().map(|name| name.0.as_str()).collect::<Vec<&str>>().join(" "))
    }
}

impl Reached {
    const EVERY: &'static str = "cone: the base metadata is unread, so every crate is checked";

    fn annotation(&self) -> Result<Annotation, Failure> {
        let said = match self {
            Reached::Every { unread, .. } => Message::new(format!("{}: {unread}", Reached::EVERY)),
            Reached::Crates { changed, depended: Resolved(depended) } => {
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
