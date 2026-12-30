mod cargo;
mod manifest;

use std::sync::Arc;

use file_ports::{Line, Location, Text};
use invariants::Ignoring;
use toml_ports::Toml;

use super::{CrateKind, CrateRoot, Feature, Package, Read, Section, Target, Workspace};
use crate::failure::Failure;
use crate::ignored::Ignored;
use crate::tree::{Site, Tree};
use cargo::Cargo;
use manifest::Manifest;

#[derive(Debug)]
pub(crate) struct Listed {
    package: Option<Package>,
    manifest: Manifest,
}

#[derive(Debug)]
struct Entry {
    given: Option<Location>,
    located: Vec<Location>,
    open: Option<Line>,
}

impl Listed {
    pub(crate) fn read(tree: &Tree, site: &Site, manifest: &Location, text: &Text) -> Result<Listed, Failure> {
        let cargo =
            text.decoded::<Toml, Cargo>().map_err(|source| Failure::Manifest { path: site.shown(manifest), source })?;
        let package = cargo.package(tree, site, manifest, &text.to_string());
        Ok(Listed { package, manifest: Manifest::new(Workspace::directory(manifest), cargo) })
    }

    pub(crate) fn above(manifest: &Location, text: &Text) -> Option<Listed> {
        let cargo = text.decoded::<Toml, Cargo>().ignoring(Ignored::Unparsed)?;
        Some(Listed { package: None, manifest: Manifest::new(Workspace::directory(manifest), cargo) })
    }
}

impl Workspace {
    pub(crate) fn of(tree: &Tree, site: &Site, listed: Vec<Listed>) -> Result<Workspace, Failure> {
        let (found, manifests): (Vec<Option<Package>>, Vec<Manifest>) =
            listed.into_iter().map(|entry| (entry.package, entry.manifest)).unzip();
        let admitted = Manifest::admitted(&manifests);
        let kept = |package: &Package| admitted.iter().any(|manifest| manifest.of(package).is_some());
        let packages: Vec<Arc<Package>> = found.into_iter().flatten().filter(kept).map(Arc::new).collect();
        let roots: Vec<CrateRoot> = packages.iter().flat_map(|package| Workspace::roots(tree, package)).collect();
        match roots.first() {
            Some(_) => Ok(Workspace { packages, roots }),
            None => Err(site.empty()),
        }
    }
}

impl Section {
    fn declared(self, cargo: &Cargo, read: Read<'_>) -> Vec<Target> {
        let given = cargo.entries(self, read).into_iter().filter_map(|entry| entry.given);
        given.map(|path| Target { path, kind: CrateKind::from(self) }).collect()
    }

    fn unopted(self, cargo: &Cargo, read: Read<'_>) -> Vec<Feature> {
        let shown = self.shown();
        let entries = cargo.entries(self, read);
        let declared: Vec<&Location> = entries.iter().flat_map(|entry| &entry.located).collect();
        let built = self.built(read.tree, read.directory);
        let missing = built.into_iter().filter(|root| !declared.contains(&&root.path)).map(|root| {
            let inside = root.path.strip_prefix(read.directory).ignoring(Ignored::Outside);
            let file = inside.as_ref().unwrap_or(&root.path).display().to_string();
            Feature { name: format!("{file} is built with no {shown} section"), line: Line::FIRST }
        });
        let open = entries
            .iter()
            .filter_map(|entry| entry.open)
            .map(|line| Feature { name: format!("{shown} target without test, doctest and bench set false"), line });
        missing.chain(open).collect()
    }
}
