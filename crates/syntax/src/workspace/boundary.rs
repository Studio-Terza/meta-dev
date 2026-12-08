mod cargo;
mod manifest;

use std::sync::Arc;

use file_ports::Location;
use invariants::Ignoring;
use toml_ports::Toml;
use variant_ports::Enumerated;

use super::{CrateRoot, Feature, Needed, Package, Read, Requires, Section, Workspace};
use crate::failure::Failure;
use crate::ignored::Ignored;
use crate::tree::Tree;
use cargo::Cargo;
use manifest::Manifest;

#[derive(Debug)]
struct Listed {
    package: Option<Package>,
    manifest: Manifest,
}

#[derive(Clone, Copy, Debug)]
struct Lined<'text> {
    cargo: &'text Cargo,
    text: &'text str,
}

impl Workspace {
    pub(crate) fn found(tree: &Tree) -> Result<Workspace, Failure> {
        let (inside, above): (Vec<&Location>, Vec<&Location>) =
            tree.manifests().partition(|manifest| manifest.under(tree.root()).is_some());
        let read: Vec<Listed> =
            inside.into_iter().map(|manifest| Workspace::listed(tree, manifest)).collect::<Result<_, _>>()?;
        let outer = above.into_iter().filter_map(|manifest| {
            let cargo: Cargo = Toml::read(tree.text(manifest)?).ignoring(Ignored::Unparsed)?;
            Some(Manifest::new(Workspace::directory(manifest), &cargo))
        });
        let (found, listed): (Vec<Option<Package>>, Vec<Manifest>) =
            read.into_iter().map(|entry| (entry.package, entry.manifest)).unzip();
        let admitted = Manifest::admitted(&listed.into_iter().chain(outer).collect::<Vec<Manifest>>());
        let packages: Vec<Arc<Package>> =
            found.into_iter().flatten().filter(|package| admitted.contains(&package.directory)).map(Arc::new).collect();
        let roots: Vec<CrateRoot> = packages.iter().flat_map(|package| Workspace::roots(tree, package)).collect();
        match roots.first() {
            Some(_) => Ok(Workspace { packages, roots }),
            None => Err(tree.empty()),
        }
    }

    fn listed(tree: &Tree, manifest: &Location) -> Result<Listed, Failure> {
        let text = tree.text(manifest).unwrap_or_default();
        let cargo: Cargo = Toml::read(text)
            .map_err(|source| Failure::Manifest { path: Location::clone(&tree.shown(manifest)), source })?;
        let directory = Workspace::directory(manifest);
        let package = cargo.named().map(|named| Package {
            name: named.to_owned(),
            manifest: tree.shown(manifest),
            features: cargo.features(text),
            dependencies: cargo.dependencies(text),
            built: cargo.built(),
            claims: cargo.claims(text),
            binaries: cargo.binaries(named),
            expands_with: cargo.local(Requires::Dependencies),
            unopted: Lined { cargo: &cargo, text }.unopted(tree, Read { directory: &directory, named }),
            declared: cargo.declared(&directory),
            directory: directory.clone(),
        });
        Ok(Listed { package, manifest: Manifest::new(directory, &cargo) })
    }
}

impl Lined<'_> {
    fn unopted(self, tree: &Tree, read: Read<'_>) -> Vec<Feature> {
        Section::VARIANTS
            .iter()
            .filter_map(|section| section.opted())
            .flat_map(|section| section.unopted(tree, read, self))
            .collect()
    }
}

impl Requires {
    fn needed(self) -> Needed {
        match self {
            Requires::Dependencies | Requires::BuildDependencies => Needed::Shipped,
            Requires::DevDependencies => Needed::Tests,
        }
    }
}

impl Section {
    fn unopted(self, tree: &Tree, read: Read<'_>, lined: Lined<'_>) -> Vec<Feature> {
        let Read { directory, named } = read;
        let shown = self.shown();
        let entries = lined.cargo.targets(self);
        let declared: Vec<Location> =
            entries.iter().flat_map(|entry| entry.read().located(self, directory, named)).collect();
        let missing = self.built(tree, directory).into_iter().filter(|root| !declared.contains(root)).map(|root| {
            let inside = root.strip_prefix(directory).ignoring(Ignored::Outside);
            let file = inside.as_ref().unwrap_or(&root).display().to_string();
            Feature { name: format!("{file} is built with no {shown} section"), line: 1 }
        });
        let open = entries.iter().filter(|entry| entry.read().unopted().is_some()).map(|entry| Feature {
            name: format!("{shown} target without test, doctest and bench set false"),
            line: entry.line(lined.text),
        });
        missing.chain(open).collect()
    }
}
