use std::collections::{BTreeMap, BTreeSet};
use std::iter;

use claims::{Item, Line};
use file_ports::{Fit, Location, Text};
use invariants::Ignoring;
use json_ports::Switch;
use pipeline::{Frontier, Walk, Walked};
use toml_ports::Toml;

use super::cargo::{Cargo, Harness, Standing};
use crate::failure::Unfound;
use crate::ignored::Ignored;
use crate::package::{Fixed, Lacking, Package, Requires, Section, Unopted};
use crate::tree::{Manifests, Tree};

#[derive(Debug)]
pub(crate) struct Manifest {
    directory: Location,
    package: Option<Package>,
    cargo: Cargo,
    depends: BTreeSet<Location>,
}

#[derive(Clone, Copy, Debug)]
struct Sited<'text> {
    cargo: &'text Cargo,
    text: &'text Text,
    directory: &'text Location,
    named: &'text Text,
}

#[derive(Debug)]
struct Demand<'tree> {
    tree: &'tree Tree,
    held: BTreeMap<Location, &'tree Location>,
    fresh: Vec<Result<Manifest, Unfound>>,
    read: Vec<Result<Manifest, Unfound>>,
}

impl Manifest {
    pub(crate) fn every(tree: &Tree) -> Result<Vec<Package>, Unfound> {
        let Manifests { inside, above } = tree.manifests();
        let outer = above.into_iter().filter_map(|path| Manifest::of(tree, path).ignoring(Ignored::Unparsed));
        let heading = outer.filter(|manifest| manifest.cargo.standing() == Standing::Heading);
        let enclosing: BTreeMap<Location, Manifest> =
            heading.map(|manifest| (manifest.directory.clone(), manifest)).collect();
        let held: BTreeMap<Location, &Location> =
            inside.into_iter().map(|path| (path.parent().unwrap_or_default(), path)).collect();
        let within = |directory: &Location| Manifest::around(directory).any(|around| held.contains_key(&around));
        let (nested, outermost): (BTreeMap<Location, &Location>, BTreeMap<Location, &Location>) =
            held.clone().into_iter().partition(|(directory, _path)| within(directory));
        let opened = outermost.values().map(|path| Manifest::of(tree, path));
        let shunned = |read: &Manifest| read.placed(&enclosing) == Fit::Broken;
        let fresh = opened.filter(|read| !read.as_ref().is_ok_and(shunned)).collect();
        let start = Demand { tree, held: nested, fresh, read: Vec::new() };
        let read: Vec<Manifest> = Walk::walked(start).into_iter().collect::<Result<_, _>>()?;
        Ok(read.into_iter().filter_map(|manifest| manifest.package).collect())
    }

    fn of(tree: &Tree, path: &Location) -> Result<Manifest, Unfound> {
        let shown = tree.shown(path);
        let text = tree.text(path).cloned().unwrap_or_default();
        let cargo: Cargo =
            Toml::read(&text).map_err(|source| Unfound::Manifest { path: Location::clone(&shown), source })?;
        let directory = path.parent().unwrap_or_default();
        let package = cargo.named().map(|named| Package {
            name: named.clone(),
            krate: Item::packaged(named),
            manifest: shown,
            dependencies: cargo.dependencies(&text),
            proc_macro: cargo.proc_macro(),
            build_script: Switch::from(tree.text(&directory.join(Fixed::Build)).is_some()),
            claims: cargo.claims(&text),
            expands_with: cargo.local(Requires::Dependencies),
            lacking: Sited { cargo: &cargo, text: &text, directory: &directory, named }.lacking(tree),
            declared: cargo.declared(&directory),
            directory: directory.clone(),
        });
        let depends = cargo.paths().map(|below| directory.join(below).normalized()).collect();
        Ok(Manifest { directory, package, cargo, depends })
    }

    fn names(&self, directory: &Location) -> Fit {
        let inside = directory.strip_prefix(&self.directory).ignoring(Ignored::Outside);
        let listed = inside.is_some_and(|at| self.cargo.admits(&at) == Fit::Whole);
        if listed || self.depends.contains(directory) { Fit::Whole } else { Fit::Broken }
    }

    fn around(directory: &Location) -> impl Iterator<Item = Location> {
        iter::successors(directory.parent(), Location::parent)
    }

    fn placed(&self, enclosing: &BTreeMap<Location, Manifest>) -> Fit {
        let nearest = Manifest::around(&self.directory).find_map(|above| enclosing.get(&above));
        match (nearest, self.cargo.standing()) {
            (Some(outer), Standing::Joining) => outer.names(&self.directory),
            (None, _) | (Some(_), Standing::Heading) => Fit::Whole,
        }
    }
}

impl Sited<'_> {
    fn lacking(self, tree: &Tree) -> Vec<Lacking> {
        [Section::Lib, Section::Bin].into_iter().flat_map(|section| self.sectioned(tree, section)).collect()
    }

    fn sectioned(self, tree: &Tree, section: Section) -> Vec<Lacking> {
        let Sited { cargo, text, directory, named } = self;
        let entries = cargo.targets(section);
        let declared: Vec<Location> =
            entries.iter().flat_map(|entry| entry.read().located(section, directory, named)).collect();
        let missing = section.built(tree, directory).into_iter().filter(|root| !declared.contains(root)).map(|root| {
            let inside = root.strip_prefix(directory).ignoring(Ignored::Outside);
            let problem = Unopted::Section { file: inside.unwrap_or(root), section };
            Lacking { problem, line: Line::default() }
        });
        let open = entries
            .iter()
            .filter(|entry| entry.read().harness() == Harness::Built)
            .map(|entry| Lacking { problem: Unopted::Optout(section), line: Line::new(entry.line(text)) });
        missing.chain(open).collect()
    }
}

impl<'tree> Frontier for Demand<'tree> {
    type Reached = Vec<Result<Manifest, Unfound>>;

    fn stepped(self) -> Walked<Demand<'tree>, Self::Reached> {
        let Demand { tree, held, fresh, read } = self;
        match fresh.first() {
            None => Walked::Reached(read),
            Some(_first) => {
                let named =
                    |directory: &Location| fresh.iter().flatten().any(|from| from.names(directory) == Fit::Whole);
                let (wanted, rest): (BTreeMap<Location, &Location>, BTreeMap<Location, &Location>) =
                    held.into_iter().partition(|(directory, _path)| named(directory));
                let next = wanted.values().map(|path| Manifest::of(tree, path)).collect();
                Walked::Going(Demand { tree, held: rest, read: read.into_iter().chain(fresh).collect(), fresh: next })
            }
        }
    }
}
