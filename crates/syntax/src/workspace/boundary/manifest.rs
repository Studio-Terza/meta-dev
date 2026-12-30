use std::collections::{BTreeMap, BTreeSet};
use std::iter;

use file_ports::Location;

use super::super::Package;
use super::cargo::Cargo;

#[derive(Debug)]
pub(crate) struct Manifest {
    directory: Location,
    cargo: Cargo,
}

impl Manifest {
    pub(crate) fn new(directory: Location, cargo: Cargo) -> Manifest {
        Manifest { directory, cargo }
    }

    pub(crate) fn of(&self, package: &Package) -> Option<&Manifest> {
        Some(self).filter(|manifest| manifest.directory == package.directory)
    }

    pub(crate) fn admitted(manifests: &[Manifest]) -> Vec<&Manifest> {
        let packaged: BTreeMap<&Location, &Manifest> = manifests
            .iter()
            .filter(|manifest| manifest.cargo.packaged().is_some())
            .map(|manifest| (&manifest.directory, manifest))
            .collect();
        let grown: BTreeMap<&Location, BTreeSet<&Location>> = manifests
            .iter()
            .filter(|manifest| manifest.cargo.rooted().is_some())
            .map(|root| (&root.directory, root.grown(&packaged).into_iter().map(|member| &member.directory).collect()))
            .collect();
        let kept = packaged.values().copied().filter(|package| {
            let enclosing = match package.cargo.rooted() {
                Some(_) => None,
                None => package.directory.ancestors().skip(1).find_map(|ancestor| grown.get(&ancestor)),
            };
            enclosing.is_none_or(|members| members.contains(&package.directory))
        });
        kept.collect()
    }

    fn grown<'held>(&'held self, packaged: &BTreeMap<&'held Location, &'held Manifest>) -> Vec<&'held Manifest> {
        let listed: BTreeMap<&Location, &Manifest> = packaged
            .iter()
            .filter(|(directory, _)| {
                directory
                    .strip_prefix(&self.directory)
                    .is_ok_and(|inside| inside.components().next().is_none() || self.cargo.admits(&inside).is_some())
            })
            .map(|(directory, manifest)| (*directory, *manifest))
            .collect();
        let widened = iter::successors(Some(listed), |known| {
            let users = known.values().copied().chain([self]);
            let depended = users.flat_map(|user| user.cargo.depended(&user.directory));
            let reached: BTreeMap<&Location, &Manifest> = depended
                .filter(|path| !known.contains_key(path))
                .filter_map(|path| packaged.get_key_value(&path))
                .map(|(directory, manifest)| (*directory, *manifest))
                .collect();
            reached.first_key_value()?;
            Some(known.iter().map(|(directory, manifest)| (*directory, *manifest)).chain(reached).collect())
        });
        let rounds = widened.zip(0..=packaged.len()).map(|(known, _round)| known);
        rounds.last().unwrap_or_default().into_values().collect()
    }
}
