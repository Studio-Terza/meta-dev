use std::collections::{BTreeMap, BTreeSet};
use std::iter;

use file_ports::Location;

use super::cargo::{Cargo, Fit, Members};

#[derive(Debug)]
pub(crate) struct Manifest {
    directory: Location,
    packaged: Option<Location>,
    members: Option<Members>,
    depends: Vec<Location>,
}

impl Manifest {
    pub(crate) fn new(directory: Location, cargo: &Cargo) -> Manifest {
        let depends = cargo.paths().map(|path| directory.join(path).normalized()).collect();
        cargo.made(|package, members| {
            let packaged = package.map(|_| directory.clone());
            Manifest { packaged, members: members.cloned(), depends, directory }
        })
    }

    pub(crate) fn admitted(manifests: &[Manifest]) -> BTreeSet<Location> {
        let by_directory: BTreeMap<&Location, &Manifest> =
            manifests.iter().map(|manifest| (&manifest.directory, manifest)).collect();
        let grown: BTreeMap<&Location, BTreeSet<Location>> = manifests
            .iter()
            .filter(|manifest| manifest.members.is_some())
            .map(|root| (&root.directory, root.grown(&by_directory)))
            .collect();
        let kept = manifests.iter().filter(|manifest| manifest.packaged.is_some()).filter(|package| {
            let enclosing = match package.members {
                Some(_) => None,
                None => package.directory.ancestors().skip(1).find_map(|ancestor| grown.get(&ancestor)),
            };
            enclosing.is_none_or(|members| members.contains(&package.directory))
        });
        kept.map(|package| package.directory.clone()).collect()
    }

    fn grown(&self, by_directory: &BTreeMap<&Location, &Manifest>) -> BTreeSet<Location> {
        let listed: BTreeSet<Location> = by_directory
            .values()
            .filter(|manifest| manifest.packaged.is_some())
            .filter(|manifest| {
                let relative = manifest.directory.strip_prefix(&self.directory);
                relative.is_ok_and(|inside| {
                    inside == Location::default()
                        || self.members.as_ref().is_some_and(|members| members.admits(&inside) == Fit::Whole)
                })
            })
            .map(|manifest| manifest.directory.clone())
            .collect();
        let packaged = |path: &Location| by_directory.get(path).and_then(|manifest| manifest.packaged.as_ref());
        let widened = iter::successors(Some(listed), |known| {
            let users = known.iter().filter_map(|path| by_directory.get(path)).chain([&self]);
            let depended: BTreeSet<Location> = users
                .flat_map(|manifest| manifest.depends.iter())
                .filter(|path| packaged(path).is_some())
                .cloned()
                .collect();
            let reached: BTreeSet<Location> = depended.difference(known).cloned().collect();
            reached.first().map(|_| known.union(&reached).cloned().collect())
        });
        widened.last().unwrap_or_default()
    }
}
