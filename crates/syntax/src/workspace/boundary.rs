mod cargo;
mod manifest;

use std::sync::Arc;

use file_ports::{Location, Text};
use invariants::Ignoring;
use number_ports::Count;
use toml_ports::Toml;

use super::{CrateRoot, Feature, Package, Read, Requires, Section, Workspace};
use crate::claims::Item;
use crate::failure::Failure;
use crate::finding::Line;
use crate::ignored::Ignored;
use crate::tree::{Manifests, Tree};
use cargo::{Cargo, Harness};
use manifest::Manifest;

#[derive(Debug)]
struct Listed {
    package: Option<Package>,
    manifest: Manifest,
}

#[derive(Clone, Copy, Debug)]
struct Lined<'text> {
    cargo: &'text Cargo,
    text: &'text Text,
}

impl Workspace {
    pub(crate) fn found(tree: &Tree) -> Result<Workspace, Failure> {
        let Manifests { inside, above } = tree.manifests();
        let read: Vec<Listed> = inside
            .into_iter()
            .filter_map(|manifest| tree.text(manifest).map(|text| Workspace::listed(tree, manifest, text)))
            .collect::<Result<_, _>>()?;
        let outer = above.into_iter().filter_map(|manifest| {
            let cargo: Cargo = Toml::read(tree.text(manifest)?).ignoring(Ignored::Unparsed)?;
            Some(Manifest::new(Workspace::directory(manifest), &cargo))
        });
        let (found, listed): (Vec<Option<Package>>, Vec<Manifest>) =
            read.into_iter().map(|entry| (entry.package, entry.manifest)).unzip();
        let admitted = Manifest::admitted(&listed.into_iter().chain(outer).collect::<Vec<Manifest>>());
        let packages: Vec<Arc<Package>> =
            found.into_iter().flatten().filter(|package| admitted.contains(&package.directory)).map(Arc::new).collect();
        let roots: Vec<CrateRoot> = packages.iter().flat_map(|package| CrateRoot::among(tree, package)).collect();
        match roots.first() {
            Some(_) => Ok(Workspace { packages, roots }),
            None => Err(tree.empty()),
        }
    }

    fn listed(tree: &Tree, manifest: &Location, text: &Text) -> Result<Listed, Failure> {
        let cargo: Cargo = Toml::read(text)
            .map_err(|source| Failure::Manifest { path: Location::clone(&tree.shown(manifest)), source })?;
        let directory = Workspace::directory(manifest);
        let package = cargo.named().map(|named| Package {
            name: named.clone(),
            krate: Item::krate(named),
            manifest: tree.shown(manifest),
            dependencies: cargo.dependencies(text),
            proc_macro: cargo.proc_macro(),
            claims: cargo.claims(text),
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
        [Section::Lib, Section::Bin].into_iter().flat_map(|section| section.unopted(tree, read, self)).collect()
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
            let file = inside.as_ref().unwrap_or(&root);
            Feature {
                name: Text::told(&format_args!("{file} is built with no {shown} section")),
                line: Line::new(Count::new(1)),
            }
        });
        let open = entries.iter().filter(|entry| entry.read().harness() == Harness::Built).map(|entry| Feature {
            name: Text::told(&format_args!("{shown} target without test, doctest and bench set false")),
            line: Line::new(entry.line(lined.text)),
        });
        missing.chain(open).collect()
    }
}
