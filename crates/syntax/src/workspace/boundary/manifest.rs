use std::collections::{BTreeMap, BTreeSet};
use std::iter;

use file_ports::{Location, Part};
use toml_ports::{Table, Value};

#[derive(Debug, Default)]
struct Members {
    listed: Vec<String>,
    excluded: Vec<String>,
}

#[derive(Debug)]
pub(crate) struct Manifest {
    directory: Location,
    packaged: Option<Location>,
    members: Option<Members>,
    depends: Vec<Location>,
}

impl Members {
    const ANY: char = '*';

    fn of(workspace: Value<'_, '_>) -> Members {
        let names = |key: &str| -> Vec<String> {
            let listed = workspace.table().and_then(|table| table.get(key)).and_then(Value::array);
            listed.map_or_default(|names| names.into_iter().filter_map(Value::text).map(str::to_owned).collect())
        };
        Members { listed: names("members"), excluded: names("exclude") }
    }

    fn admits(&self, relative: &Location) -> Option<&String> {
        let excluded = Members::matching(&self.excluded, relative);
        Members::matching(&self.listed, relative).filter(|_| excluded.is_none())
    }

    fn matching<'list>(patterns: &'list [String], relative: &Location) -> Option<&'list String> {
        patterns.iter().find(|pattern| Members::matches(pattern, relative).is_some())
    }

    fn matches<'pattern>(pattern: &'pattern str, relative: &Location) -> Option<&'pattern str> {
        let written = Location::from(pattern);
        let wanted: Vec<Part<'_>> = written.components().filter(|part| matches!(part, Part::Named(_))).collect();
        let found: Vec<Part<'_>> = relative.components().collect();
        let fitting = wanted.iter().zip(&found).all(|(expected, part)| {
            let letters: Vec<char> = expected.as_os_str().to_string_lossy().chars().collect();
            let spelled: Vec<char> = part.as_os_str().to_string_lossy().chars().collect();
            Members::fits(&letters, &spelled).is_some()
        });
        (wanted.len() == found.len() && fitting).then_some(pattern)
    }

    fn fits<'text>(pattern: &[char], text: &'text [char]) -> Option<&'text [char]> {
        let starred = |at: &usize| pattern.get(*at) == Some(&Members::ANY);
        let widened = |positions: BTreeSet<usize>| -> BTreeSet<usize> {
            let skips = positions
                .iter()
                .flat_map(|at| (*at..pattern.len()).take_while(|next| starred(next)).map(|star| star + 1));
            positions.iter().copied().chain(skips.collect::<Vec<usize>>()).collect()
        };
        let reached = text.iter().fold(widened(BTreeSet::from([0])), |positions, letter| {
            let stepped = positions.iter().filter_map(|at| match pattern.get(*at) {
                Some(&Members::ANY) => Some(*at),
                Some(expected) if expected == letter => Some(at + 1),
                Some(_) | None => None,
            });
            widened(stepped.collect())
        });
        reached.contains(&pattern.len()).then_some(text)
    }
}

impl Manifest {
    const DEPENDENCIES: [&'static str; 3] = ["dependencies", "dev-dependencies", "build-dependencies"];

    pub(crate) fn new(directory: Location, table: Table<'_, '_>) -> Manifest {
        let workspace = table.get("workspace");
        let shared = workspace.and_then(Value::table).and_then(|inner| inner.get("dependencies"));
        let sections = Manifest::DEPENDENCIES.iter().filter_map(|name| table.get(name)).chain(shared);
        let depends = sections
            .filter_map(Value::table)
            .flat_map(Table::values)
            .filter_map(|dependency| dependency.table().and_then(|inner| inner.get("path")))
            .filter_map(Value::text)
            .map(|path| directory.join(path).normalized())
            .collect();
        let packaged = table.get("package").map(|_| directory.clone());
        Manifest { packaged, members: workspace.map(Members::of), depends, directory }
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
                    inside.as_os_str().is_empty()
                        || self.members.as_ref().and_then(|members| members.admits(&inside)).is_some()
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
