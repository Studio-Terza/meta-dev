mod cargo;
mod manifest;

use std::sync::Arc;

use file_ports::Location;
use invariants::Ignoring;
use toml_ports::Toml;
use variant_ports::Enumerated;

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
    open: Option<usize>,
}

impl Listed {
    pub(crate) fn read(tree: &Tree, site: &Site, manifest: &Location, text: &str) -> Result<Listed, Failure> {
        let cargo: Cargo =
            Toml::read(text).map_err(|source| Failure::Manifest { path: site.shown(manifest), source })?;
        let directory = Workspace::directory(manifest);
        let package = cargo.named().map(|named| {
            let read = Read { directory: &directory, named, text };
            Package {
                name: named.to_owned(),
                manifest: Arc::new(site.shown(manifest)),
                features: cargo.features(text),
                claims: cargo.claims(),
                binaries: cargo.binaries(named),
                unopted: Section::VARIANTS
                    .iter()
                    .filter_map(|section| section.opted())
                    .flat_map(|section| section.unopted(tree, &cargo, read))
                    .collect(),
                declared: Section::VARIANTS.iter().flat_map(|section| section.declared(&cargo, read)).collect(),
                directory: directory.clone(),
            }
        });
        Ok(Listed { package, manifest: Manifest::new(directory, cargo) })
    }

    pub(crate) fn above(manifest: &Location, text: &str) -> Option<Listed> {
        let cargo: Cargo = Toml::read(text).ignoring(Ignored::Unparsed)?;
        Some(Listed { package: None, manifest: Manifest::new(Workspace::directory(manifest), cargo) })
    }
}

impl Workspace {
    pub(crate) fn of(tree: &Tree, site: &Site, listed: Vec<Listed>) -> Result<Workspace, Failure> {
        let (found, manifests): (Vec<Option<Package>>, Vec<Manifest>) =
            listed.into_iter().map(|entry| (entry.package, entry.manifest)).unzip();
        let admitted = Manifest::admitted(&manifests);
        let packages: Vec<Arc<Package>> =
            found.into_iter().flatten().filter(|package| admitted.contains(&package.directory)).map(Arc::new).collect();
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

    fn unopted(self, tree: &Tree, cargo: &Cargo, read: Read<'_>) -> Vec<Feature> {
        let shown = self.shown();
        let entries = cargo.entries(self, read);
        let declared: Vec<&Location> = entries.iter().flat_map(|entry| &entry.located).collect();
        let built = self.built(tree, read.directory);
        let missing = built.into_iter().filter(|root| !declared.contains(&root)).map(|root| {
            let inside = root.strip_prefix(read.directory).ignoring(Ignored::Outside);
            let file = inside.as_ref().unwrap_or(&root).display().to_string();
            Feature { name: format!("{file} is built with no {shown} section"), line: 1 }
        });
        let open = entries
            .iter()
            .filter_map(|entry| entry.open)
            .map(|line| Feature { name: format!("{shown} target without test, doctest and bench set false"), line });
        missing.chain(open).collect()
    }
}
