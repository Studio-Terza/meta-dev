mod manifest;

use std::sync::Arc;

use file_ports::Location;
use invariants::Ignoring;
use toml_ports::{Document, Key, Switch, Table, Value};
use variant_ports::Enumerated;

use super::{
    Built, Claim, Claimed, CrateKind, CrateRoot, Dependency, Feature, Fixed, Folder, Needed, Package, Read, Requires,
    Section, Target, Workspace,
};
use crate::failure::Failure;
use crate::ignored::Ignored;
use crate::tree::Tree;
use manifest::Manifest;

#[derive(Debug)]
struct Listed {
    package: Option<Package>,
    manifest: Manifest,
}

#[derive(Clone, Copy, Debug)]
struct Listing<'value> {
    key: Key<'value>,
    path: Option<&'value str>,
}

impl Workspace {
    const PROC_MACRO: &'static str = "proc-macro";
    const METADATA: &'static str = "metadata";
    const PORT: &'static str = "port";
    const OWNS: &'static str = "owns";
    const NAME: &'static str = "name";
    const PATH: &'static str = "path";

    pub(crate) fn found(tree: &Tree) -> Result<Workspace, Failure> {
        let (inside, above): (Vec<&Location>, Vec<&Location>) =
            tree.manifests().partition(|manifest| manifest.under(tree.root()).is_some());
        let read: Vec<Listed> =
            inside.into_iter().map(|manifest| Workspace::listed(tree, manifest)).collect::<Result<_, _>>()?;
        let outer = above.into_iter().filter_map(|manifest| {
            let document = Document::read(tree.text(manifest)?).ignoring(Ignored::Unparsed)?;
            Some(Manifest::new(Workspace::directory(manifest), document.table()))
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
        let document = Document::read(text)
            .map_err(|source| Failure::Manifest { path: Location::clone(&tree.shown(manifest)), source })?;
        let table = document.table();
        let directory = Workspace::directory(manifest);
        let name = table.get("package").and_then(|package| Workspace::string(package, "name"));
        let package = name.map(|named| Package {
            name: named.to_owned(),
            manifest: tree.shown(manifest),
            features: Workspace::features(table),
            dependencies: Workspace::dependencies(table),
            built: Workspace::built(table),
            claims: Workspace::claims(table),
            binaries: Workspace::binaries(table, named),
            expands_with: Workspace::local(table, Requires::Dependencies),
            unopted: Workspace::unopted(tree, Read { directory: &directory, named }, table),
            declared: Workspace::declared(&directory, table),
            directory: directory.clone(),
        });
        Ok(Listed { package, manifest: Manifest::new(directory, table) })
    }

    fn string<'value>(value: Value<'value, '_>, key: &str) -> Option<&'value str> {
        value.table().and_then(|table| table.get(key)).and_then(Value::text)
    }

    fn binaries(table: Table<'_, '_>, named: &str) -> Vec<String> {
        let declared = table.get(Section::Bin.key()).map_or_default(Value::each);
        let listed = declared.into_iter().filter_map(|target| Workspace::string(target, Workspace::NAME));
        [named].into_iter().chain(listed).map(str::to_owned).collect()
    }

    fn claims(table: Table<'_, '_>) -> Vec<Claim> {
        let package = table.get("package").and_then(Value::table);
        let metadata = package.and_then(|inner| inner.get(Workspace::METADATA)).and_then(Value::table);
        let declared = metadata.and_then(|inner| inner.get(Workspace::PORT)).and_then(Value::table);
        let owned = declared.and_then(|port| port.get(Workspace::OWNS)).and_then(Value::table);
        owned.map_or_default(|owns| {
            owns.keys()
                .into_iter()
                .filter_map(|key| {
                    let claimed = Claimed::VARIANTS.iter().find(|kind| <&str>::from(**kind) == key.name())?;
                    let listed = owns.get(key.name()).and_then(Value::array)?;
                    let line = key.line();
                    let texts = listed.into_iter().filter_map(Value::text);
                    Some(texts.map(|name| Claim { claimed: *claimed, name: name.to_owned(), line }).collect::<Vec<_>>())
                })
                .flatten()
                .collect()
        })
    }

    fn built(table: Table<'_, '_>) -> Built {
        let library = table.get(Section::Lib.key()).and_then(Value::table);
        match library.and_then(|lib| lib.get(Workspace::PROC_MACRO)).and_then(Value::switch) {
            Some(Switch::On) => Built::ProcMacro,
            Some(Switch::Off) | None => Built::Plain,
        }
    }

    fn listing<'value>(table: Table<'value, '_>, section: Requires) -> Vec<Listing<'value>> {
        let listed = table.get(section.key()).and_then(Value::table);
        listed.map_or_default(|dependencies| {
            dependencies
                .keys()
                .into_iter()
                .map(|key| {
                    let declared = dependencies.get(key.name()).and_then(Value::table);
                    Listing { key, path: declared.and_then(|inner| inner.get(Workspace::PATH)).and_then(Value::text) }
                })
                .collect()
        })
    }

    fn local(table: Table<'_, '_>, section: Requires) -> Vec<String> {
        let listing = Workspace::listing(table, section).into_iter();
        listing.filter_map(|listed| listed.path.map(|_| listed.key.name().to_owned())).collect()
    }

    fn dependencies(table: Table<'_, '_>) -> Vec<Dependency> {
        Requires::VARIANTS
            .iter()
            .flat_map(|section| {
                let foreign = Workspace::listing(table, *section).into_iter().filter(|listed| listed.path.is_none());
                foreign
                    .map(|Listing { key, .. }| Dependency {
                        name: key.name().chars().map(|letter| if letter == '-' { '_' } else { letter }).collect(),
                        needed: section.needed(),
                        line: key.line(),
                    })
                    .collect::<Vec<Dependency>>()
            })
            .collect()
    }

    fn features(table: Table<'_, '_>) -> Vec<Feature> {
        let declared = table.get("features").and_then(Value::table);
        declared.map_or_default(|features| {
            features.keys().into_iter().map(|key| Feature { name: key.name().to_owned(), line: key.line() }).collect()
        })
    }

    fn unopted(tree: &Tree, read: Read<'_>, table: Table<'_, '_>) -> Vec<Feature> {
        Section::VARIANTS
            .iter()
            .filter_map(|section| section.opted())
            .flat_map(|section| section.unopted(tree, read, table))
            .collect()
    }

    fn declared(directory: &Location, table: Table<'_, '_>) -> Vec<Target> {
        Section::VARIANTS
            .iter()
            .flat_map(|section| {
                let kind = CrateKind::from(*section);
                table
                    .get(section.key())
                    .map_or_default(Value::each)
                    .into_iter()
                    .filter_map(|target| Workspace::string(target, Workspace::PATH))
                    .map(|path| Target { path: directory.join(path), kind })
                    .collect::<Vec<Target>>()
            })
            .collect()
    }
}

impl Requires {
    fn key(self) -> &'static str {
        self.into()
    }

    fn needed(self) -> Needed {
        match self {
            Requires::Dependencies | Requires::BuildDependencies => Needed::Shipped,
            Requires::DevDependencies => Needed::Tests,
        }
    }
}

impl Section {
    const OPT_OUTS: [&'static str; 3] = ["test", "doctest", "bench"];

    fn unopted(self, tree: &Tree, read: Read<'_>, table: Table<'_, '_>) -> Vec<Feature> {
        let Read { directory, named } = read;
        let shown = self.shown();
        let entries: Vec<Table<'_, '_>> =
            table.get(self.key()).map_or_default(Value::each).into_iter().filter_map(Value::table).collect();
        let declared: Vec<Location> = entries.iter().flat_map(|entry| self.paths(directory, named, *entry)).collect();
        let missing = self.built(tree, directory).into_iter().filter(|root| !declared.contains(root)).map(|root| {
            let inside = root.strip_prefix(directory).ignoring(Ignored::Outside);
            let file = inside.as_ref().unwrap_or(&root).display().to_string();
            Feature { name: format!("{file} is built with no {shown} section"), line: 1 }
        });
        let unopted = entries.into_iter().filter(|entry| {
            !Section::OPT_OUTS.iter().all(|key| entry.get(key).and_then(Value::switch) == Some(Switch::Off))
        });
        let lined = unopted.map(|entry| Feature {
            name: format!("{shown} target without test, doctest and bench set false"),
            line: entry.keys().into_iter().map(Key::line).min().unwrap_or(1),
        });
        missing.chain(lined).collect()
    }

    fn paths(self, directory: &Location, named: &str, entry: Table<'_, '_>) -> Vec<Location> {
        let given = entry.get(Workspace::PATH).and_then(Value::text);
        let name = entry.get("name").and_then(Value::text).unwrap_or(named);
        let bins = directory.join(Folder::Bins.spelled());
        given.map_or_else(
            || match self {
                Section::Bin => vec![
                    directory.join(Fixed::Binary.spelled()),
                    bins.join(format!("{name}.{}", Workspace::SOURCE_EXTENSION)),
                    bins.join(name).join(Workspace::MAIN),
                ],
                Section::Lib | Section::Test | Section::Example | Section::Bench => {
                    vec![directory.join(Fixed::Library.spelled())]
                }
            },
            |path| vec![directory.join(path)],
        )
    }
}
