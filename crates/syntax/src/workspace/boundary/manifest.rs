use std::collections::{BTreeMap, BTreeSet};
use std::iter;

use file_ports::Location;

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

    pub(crate) fn admitted(manifests: &[Manifest]) -> BTreeSet<Location> {
        let packaged: BTreeMap<&Location, &Manifest> = manifests
            .iter()
            .filter(|manifest| manifest.cargo.named().is_some())
            .map(|manifest| (&manifest.directory, manifest))
            .collect();
        let grown: BTreeMap<&Location, BTreeSet<&Location>> = manifests
            .iter()
            .filter(|manifest| manifest.cargo.members().is_some())
            .map(|root| (&root.directory, root.grown(&packaged).into_iter().map(|member| &member.directory).collect()))
            .collect();
        let kept = packaged.values().filter(|package| {
            let enclosing = match package.cargo.members() {
                Some(_) => None,
                None => package.directory.ancestors().skip(1).find_map(|ancestor| grown.get(&ancestor)),
            };
            enclosing.is_none_or(|members| members.contains(&package.directory))
        });
        kept.map(|package| package.directory.clone()).collect()
    }

    fn grown<'held>(&'held self, packaged: &BTreeMap<&'held Location, &'held Manifest>) -> Vec<&'held Manifest> {
        let listed: BTreeMap<&Location, &Manifest> = packaged
            .iter()
            .filter(|(directory, _)| {
                directory
                    .strip_prefix(&self.directory)
                    .is_ok_and(|inside| inside.as_os_str().is_empty() || self.cargo.admits(&inside).is_some())
            })
            .map(|(directory, manifest)| (*directory, *manifest))
            .collect();
        let widened = iter::successors(Some(listed), |known| {
            let users = known.values().copied().chain([self]);
            let depended = users.flat_map(|user| user.cargo.paths().map(|path| user.directory.join(path).normalized()));
            let reached: BTreeMap<&Location, &Manifest> = depended
                .filter(|path| !known.contains_key(path))
                .filter_map(|path| packaged.get_key_value(&path))
                .map(|(directory, manifest)| (*directory, *manifest))
                .collect();
            reached.first_key_value()?;
            Some(known.iter().map(|(directory, manifest)| (*directory, *manifest)).chain(reached).collect())
        });
        widened.last().unwrap_or_default().into_values().collect()
    }
}
