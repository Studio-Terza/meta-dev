use std::collections::{BTreeMap, BTreeSet};
use std::{fmt, iter};

use dispatch_ports::{Call, DispatchFailure, Ran};
use file_ports::{Files, Kind, Line, Location, Naming, Text};
use invariants::Ignoring;
use json_ports::{Json, Switch};
use newtype::Newtype;
use timer_ports::Timeout;

use crate::failure::Failure;
use crate::file::{File, Place};
use crate::ignored::Ignored;
use crate::lint::Found;
use crate::words::Words;

#[derive(json_derive::Foreign, Debug, serde::Deserialize)]
pub struct Metadata {
    packages: Vec<Package>,
    workspace_root: Location,
}

#[derive(Debug, serde::Deserialize)]
pub(crate) struct Package {
    name: String,
    manifest_path: Location,
    targets: Vec<Target>,
    dependencies: Vec<Dependency>,
    features: BTreeMap<String, Vec<String>>,
    metadata: Option<Declared>,
}

#[derive(Debug, serde::Deserialize)]
struct Target {
    name: String,
    kind: Vec<String>,
    src_path: Location,
    test: Switch,
    doctest: Switch,
}

#[derive(Debug, serde::Deserialize)]
struct Dependency {
    name: String,
    kind: Option<String>,
}

#[derive(Debug, serde::Deserialize)]
struct Declared {
    port: Option<Present>,
    shape: Option<Present>,
    feature: Option<Present>,
}

#[derive(Debug, serde::Deserialize)]
struct Present {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Charter {
    Port,
    Shape,
    Feature,
    Plain,
}

impl Metadata {
    const PROGRAM: &'static str = "cargo";
    const WORDS: [&'static str; 5] = ["metadata", "--no-deps", "--offline", "--format-version", "1"];
    const SECONDS: u32 = 60;

    #[must_use]
    pub fn asked(root: Location) -> Call {
        let words = Metadata::WORDS.map(str::to_owned).to_vec();
        Call::new(Metadata::PROGRAM, words, root, Timeout::new(Metadata::SECONDS))
    }

    pub fn told(ran: Result<Ran, DispatchFailure>) -> Result<Metadata, Failure> {
        match ran? {
            Ran::Succeeded(printed) => Ok(printed.decoded::<Json, Metadata>()?),
            Ran::Failed(_printed, complained) => Err(Failure::Refused(complained)),
            Ran::Overdue => Err(Failure::Overdue),
        }
    }

    pub fn files(&self, files: &impl Files) -> Result<Vec<File<'_>>, Failure> {
        let targets =
            self.packages.iter().flat_map(|package| package.targets.iter().map(move |target| (package, target)));
        let tops: BTreeSet<Location> = targets
            .filter_map(|(package, target)| {
                let folder = package.manifest_path.parent()?;
                let inside = target.src_path.strip_prefix(&folder).ignoring(Ignored::Beyond)?;
                Some(folder.join(inside.top()?))
            })
            .collect();
        let read =
            tops.into_iter().flat_map(|top| Metadata::below(files, top)).map(|path| match files.read_text(&path) {
                Ok(text) => Ok((path, text)),
                Err(source) => Err(Failure::Unread { path, source }),
            });
        let sources = read.collect::<Result<BTreeMap<Location, Text>, Failure>>()?;
        sources.iter().map(|(path, text)| self.file(path, text)).collect()
    }

    fn below(files: &impl Files, top: Location) -> Vec<Location> {
        let levels = iter::successors(Some(vec![top]), |level| {
            let folders = level.iter().filter(|path| files.kind(path) == Kind::Directory);
            let listed =
                folders.flat_map(|folder| files.entries(folder).ignoring(Ignored::Unlisted).unwrap_or_default());
            Some(listed.filter(|path| path.hidden().is_none()).collect())
        });
        let rust = Some(Location::from("rs"));
        levels
            .take_while(|level| !level.is_empty())
            .flatten()
            .filter(|path| path.name(Naming::Extension) == rust)
            .collect()
    }

    pub fn file(&self, path: &Location, text: &Text) -> Result<File<'_>, Failure> {
        let shown = self.workspace_root.relative(path);
        let holding = self.packages.iter().filter_map(|package| {
            let folder = package.manifest_path.parent()?;
            Some((path.strip_prefix(&folder).ignoring(Ignored::Beyond)?, folder, package))
        });
        let nearest = holding.max_by(|(_, one, _), (_, two, _)| one.cmp(two));
        let (within, _, package) = nearest.ok_or_else(|| Failure::Homeless(shown.clone()))?;
        File::read(package, within, shown, text)
    }

    pub(crate) fn first(&self, said: impl fmt::Display) -> Option<Found> {
        self.packages.first().map(|package| self.found(package, said))
    }

    fn found(&self, package: &Package, said: impl fmt::Display) -> Found {
        Found::at(&self.workspace_root.relative(&package.manifest_path), Line::FIRST, said)
    }

    pub(crate) fn untested(&self) -> Vec<Found> {
        let targets =
            self.packages.iter().flat_map(|package| package.targets.iter().map(move |target| (package, target)));
        let shipped = targets.filter(|(_, target)| target.kind.iter().all(|kind| kind != "test"));
        let open = shipped.filter(|(_, target)| [target.test, target.doctest].contains(&Switch::On));
        open.map(|(package, target)| {
            self.found(package, format_args!("target {} without test, doctest and bench set false", target.name))
        })
        .collect()
    }

    pub(crate) fn beside(&self) -> Vec<Found> {
        let features = self.packages.iter().filter(|package| package.charter() == Charter::Feature);
        let edges = features.flat_map(|package| package.dependencies.iter().map(move |needed| (package, needed)));
        let built = edges.filter(|(_, needed)| needed.kind.as_deref() != Some("dev"));
        let astray = built.filter(|(_, needed)| {
            let own = self.packages.iter().find(|package| package.name == needed.name);
            own.is_some_and(|package| matches!(package.charter(), Charter::Feature | Charter::Plain))
        });
        astray.map(|(package, needed)| self.found(package, format_args!("depends on {}", needed.name))).collect()
    }

    pub(crate) fn users(&self, package: &Package) -> Place {
        let edges = self.packages.iter().flat_map(|each| &each.dependencies);
        let kinds: BTreeSet<Option<&str>> =
            edges.filter(|needed| needed.name == package.name).map(|needed| needed.kind.as_deref()).collect();
        if kinds == BTreeSet::from([Some("dev")]) { Place::Tests } else { Place::Shipped }
    }

    pub(crate) fn tested(&self) -> Vec<Found> {
        let features =
            self.packages.iter().flat_map(|package| package.features.keys().map(move |name| (package, name)));
        let tested = features.filter(|(_, name)| Words::among(name, &Words::TESTING).is_some());
        tested.map(|(package, name)| self.found(package, format_args!("test feature {name}"))).collect()
    }
}

impl Package {
    pub(crate) fn charter(&self) -> Charter {
        match &self.metadata {
            Some(Declared { feature: Some(Present {}), .. }) => Charter::Feature,
            Some(Declared { shape: Some(Present {}), .. }) => Charter::Shape,
            Some(Declared { port: Some(Present {}), .. }) => Charter::Port,
            Some(Declared { port: None, shape: None, feature: None }) | None => Charter::Plain,
        }
    }
}
