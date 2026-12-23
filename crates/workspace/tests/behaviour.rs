use std::collections::{BTreeMap, BTreeSet};
use std::io;

use claims::{Item, Line};
use file_ports::{Bytes, Location, Part, Text};
use json_derive::Ours;
use json_ports::Switch;
use test_failure::{Exit, Failed, Passed};
use toml_derive::Configured;
use toml_ports::Configured;
use workspace::{
    Charter, Claim, Claimed, CrateKind, Dependency, Holding, Lacking, Package, Reading, Reads, Rooted, Stage, Tree,
    Unfound, Workspace,
};

#[derive(Configured, Debug, serde::Deserialize)]
#[configured("files.toml")]
struct Files {
    library: Location,
    gone: Location,
    said: Text,
    undecoded: Bytes,
    given: Location,
    root: Location,
    reads: Walking,
    grown: Grown,
}

#[derive(Debug, serde::Deserialize)]
struct Walking {
    root: Location,
    above: Vec<Location>,
    entered: Vec<Vec<Location>>,
    passed: Vec<Vec<Location>>,
    read: Vec<Location>,
    unread: Vec<Location>,
}

#[derive(Debug, serde::Deserialize)]
struct Grown {
    given: Location,
    sources: Vec<Location>,
    below: Vec<Location>,
    folder: Location,
    unheld: Vec<Location>,
    spotted: Showing,
    shown: Vec<Showing>,
    inner: Showing,
    smells: Noted,
    files: BTreeMap<Location, Text>,
}

#[derive(Debug, serde::Deserialize)]
struct Showing {
    path: Location,
    shown: Location,
}

#[derive(Debug, Default, PartialEq, Eq, serde::Deserialize, Ours)]
struct Noted {
    said: Text,
}

#[derive(Configured, Debug, serde::Deserialize)]
#[configured("packages.toml")]
struct Packages {
    discovered: Vec<Discovered>,
    described: Described,
    situated: Situated,
    refused: Vec<Refused>,
}

#[derive(Debug, serde::Deserialize)]
struct Discovered {
    given: Location,
    kept: BTreeSet<Text>,
    files: BTreeMap<Location, Text>,
}

#[derive(Debug, serde::Deserialize)]
struct Described {
    files: BTreeMap<Location, Text>,
    package: Vec<Told>,
}

#[derive(Debug, PartialEq, Eq, serde::Deserialize)]
struct Told {
    name: Text,
    manifest: Location,
    charter: Charter,
    stage: Stage,
    build_script: Switch,
    over: Vec<Text>,
    dependencies: BTreeSet<Stated>,
    claims: Vec<Owned>,
    lacking: Vec<Stated>,
    roots: Vec<Kinded>,
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, serde::Deserialize)]
struct Stated {
    said: Text,
    line: Line,
}

#[derive(Debug, PartialEq, Eq, serde::Deserialize)]
struct Kinded {
    kind: CrateKind,
    path: Location,
}

#[derive(Debug, PartialEq, Eq, serde::Deserialize)]
struct Owned {
    claimed: Claimed,
    name: Text,
    path: Vec<Text>,
    line: Line,
}

#[derive(Debug, serde::Deserialize)]
struct Situated {
    name: Text,
    declared: Vec<Text>,
    undeclared: Vec<Text>,
    places: Vec<Kinded>,
    unplaced: Vec<Location>,
}

#[derive(Debug, serde::Deserialize)]
struct Refused {
    why: Why,
    files: BTreeMap<Location, Text>,
}

#[derive(Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
enum Why {
    Empty(Location),
    Unparsed(Location),
    Unread(Location),
}

impl From<Unfound> for Why {
    fn from(unfound: Unfound) -> Why {
        match unfound {
            Unfound::NoSources { path } => Why::Empty(path),
            Unfound::Manifest { path, .. } => Why::Unparsed(path),
            Unfound::Read { path, .. } => Why::Unread(path),
        }
    }
}

impl Why {
    fn named(files: &BTreeMap<Location, Text>, given: &Location) -> Result<BTreeSet<Text>, Why> {
        let tree = Tree::of(&Holding::from(files.clone()), &Location::default(), given)?;
        let Workspace { packages, .. } = Workspace::found(&tree)?;
        Ok(packages.iter().map(|package| package.name.clone()).collect())
    }
}

impl Told {
    fn of(package: &Package, found: &Workspace) -> Told {
        let own = found.roots.iter().filter(|root| root.package.name == package.name);
        Told {
            name: package.name.clone(),
            manifest: Location::clone(&package.manifest),
            charter: package.charter(),
            stage: package.stage(&found.packages),
            build_script: package.build_script,
            over: package.built_over().map(|krate| Text::from(&krate)).collect(),
            dependencies: package.dependencies.iter().map(Stated::from).collect(),
            claims: package.claims.iter().map(Owned::from).collect(),
            lacking: package.lacking.iter().map(Stated::from).collect(),
            roots: own.map(|root| Kinded { kind: root.target.kind, path: root.target.path.clone() }).collect(),
        }
    }
}

impl From<&Dependency> for Stated {
    fn from(dependency: &Dependency) -> Stated {
        Stated { said: Text::from(&dependency.krate), line: dependency.line }
    }
}

impl From<&Lacking> for Stated {
    fn from(lacking: &Lacking) -> Stated {
        Stated { said: Text::told(&lacking.problem), line: lacking.line }
    }
}

impl From<&Claim> for Owned {
    fn from(claim: &Claim) -> Owned {
        Owned {
            claimed: claim.claimed,
            name: claim.name.clone(),
            path: claim.path.iter().map(Text::from).collect(),
            line: claim.line,
        }
    }
}

#[test]
fn a_holding_keeps_the_text_of_every_file_it_is_handed_and_passes_over_what_was_missing() -> Result<Exit, Failed> {
    let Files { library, gone, said, .. } = Files::configured()?;
    let missing = io::Error::from(io::ErrorKind::NotFound);
    let read = BTreeMap::from([(library.clone(), Ok(said.clone())), (gone.clone(), Err(missing.into()))]);
    let holding = Holding::from(BTreeMap::<Location, Text>::new()).added(read);
    let kept: Vec<&Location> = holding.below(&library).collect();
    Passed::all([
        Passed::equal(&holding.text(&library), &Some(&said)),
        Passed::equal(&holding.text(&gone), &None),
        Passed::equal(&kept, &vec![&library]),
    ])
}

#[test]
fn a_file_held_as_bytes_is_text_when_it_decodes_and_unread_when_it_does_not() -> Result<Exit, Failed> {
    let Files { library, gone, said, undecoded, root, .. } = Files::configured()?;
    let held = [(library.clone(), Bytes::from(&said)), (gone.clone(), undecoded)];
    let holding = Holding::from(BTreeMap::from(held));
    let unread = Tree::of(&holding, &Location::default(), &root).map(|tree| tree.text(&library).cloned());
    Passed::all([
        Passed::equal(&holding.text(&library), &Some(&said)),
        Passed::equal(&holding.text(&gone), &None),
        Passed::equal(&unread.map_err(Why::from), &Err(Why::Unread(gone))),
    ])
}

#[test]
fn a_tree_is_the_one_at_the_root_the_holding_was_canonicalised_for() -> Result<Exit, Failed> {
    let Files { library, said, given, root, .. } = Files::configured()?;
    let working = Location::default();
    let holding = || Holding::from(BTreeMap::from([(library.clone(), said.clone())]));
    let rooted = holding().rooted(&given, Ok(root));
    let read = |held: &Holding| Tree::of(held, &working, &given).map(|tree| tree.text(&library).cloned());
    Passed::all([
        Passed::equal(&read(&rooted)?, &Some(said.clone())),
        Passed::equal(&read(&holding()).map_err(Why::from), &Err(Why::Unread(given.clone()))),
    ])
}

#[test]
fn a_walk_reads_manifests_and_sources_and_enters_no_cache_or_repository() -> Result<Exit, Failed> {
    let Walking { root, above, entered, passed, read, unread } = Files::configured()?.reads;
    let entering = |every: &[Vec<Location>], reading: Reading| {
        Passed::all(every.iter().map(|entries| Passed::equal(&Reads::entered(entries), &reading)))
    };
    let filed = |every: &[Location], reading: Reading| {
        Passed::all(every.iter().map(|path| Passed::equal(&Reads::file(path), &reading)))
    };
    Passed::all([
        Passed::equal(&Reads::above(&root), &above),
        entering(&entered, Reading::Read),
        entering(&passed, Reading::Passed),
        filed(&read, Reading::Read),
        filed(&unread, Reading::Passed),
    ])
}

#[test]
fn a_tree_holds_what_is_under_its_root_and_shows_a_path_as_it_was_given() -> Result<Exit, Failed> {
    let Grown { given, sources, below, folder, unheld, spotted, shown, inner, smells, files } =
        Files::configured()?.grown;
    let working = Location::default();
    let holding = Holding::from(files);
    let tree = Tree::of(&holding, &working, &given)?;
    let within = Tree::of(&holding, &given, &Location::from(Part::Current))?;
    let place = tree.spotted(&spotted.path);
    let shows = shown.iter().map(|showing| Passed::equal(&*tree.shown(&showing.path), &showing.shown));
    Passed::all([
        Passed::equal(&tree.sources().cloned().collect(), &sources),
        Passed::equal(&tree.below(&folder).cloned().collect(), &below),
        Passed::all(unheld.iter().map(|path| Passed::equal(&tree.text(path), &None))),
        Passed::equal(&(&place.real, &*place.shown), &(&spotted.shown, &spotted.shown)),
        Passed::all(shows),
        Passed::equal(&*within.shown(&inner.path), &inner.shown),
        Passed::equal(&tree.rooted::<Noted>(&holding, Rooted::Smells)?, &smells),
        Passed::equal(&tree.rooted::<Noted>(&holding, Rooted::Audit)?, &Noted::default()),
    ])
}

#[test]
fn a_workspace_holds_the_packages_a_manifest_lists_or_depends_on_by_path() -> Result<Exit, Failed> {
    Passed::all(Packages::configured()?.discovered.iter().map(|case| {
        let named = Why::named(&case.files, &case.given);
        Passed::equal(&named, &Ok(case.kept.clone()))
    }))
}

#[test]
fn a_package_is_read_from_its_manifest_with_every_root_it_builds() -> Result<Exit, Failed> {
    let Described { files, package } = Packages::configured()?.described;
    let found = Workspace::found(&Tree::of(&Holding::from(files), &Location::default(), &Location::default())?)?;
    let told =
        |named: &Told| found.packages.iter().find(|read| read.name == named.name).map(|read| Told::of(read, &found));
    let read = Passed::all(package.iter().map(|named| Passed::equal(&told(named).as_ref(), &Some(named))));
    Passed::all([read, Passed::equal(&found.packages.len(), &package.len())])
}

#[test]
fn a_package_places_its_files_by_folder_and_answers_for_the_crates_it_declares() -> Result<Exit, Failed> {
    let Packages { described, situated, .. } = Packages::configured()?;
    let Situated { name, declared, undeclared, places, unplaced } = situated;
    let tree = Tree::of(&Holding::from(described.files), &Location::default(), &Location::default())?;
    let found = Workspace::found(&tree)?;
    let package = found.packages.iter().find(|package| package.name == name).ok_or(name)?;
    let declares = |krate: &Text| package.declares(&Item::packaged(krate)).map(|stated| Text::from(&stated.krate));
    Passed::all([
        Passed::all(places.iter().map(|place| Passed::equal(&package.situated(&place.path), &Some(place.kind)))),
        Passed::all(unplaced.iter().map(|place| Passed::equal(&package.situated(place), &None))),
        Passed::all(declared.iter().map(|krate| Passed::equal(&declares(krate).as_ref(), &Some(krate)))),
        Passed::all(undeclared.iter().map(|krate| Passed::equal(&declares(krate), &None))),
    ])
}

#[test]
fn a_tree_with_no_source_or_an_unread_manifest_is_no_workspace() -> Result<Exit, Failed> {
    Passed::all(Packages::configured()?.refused.into_iter().map(|refused| {
        let given = Files::configured()?.root;
        Passed::equal(&Why::named(&refused.files, &given), &Err(refused.why))
    }))
}
