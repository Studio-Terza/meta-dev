use std::collections::BTreeSet;

use failure_derive::Embedded;
use file_ports::{Location, Text};
use test_failure::{Embedded, Tree};

#[derive(Embedded)]
#[embedded(".embedded")]
struct Held;

#[derive(Debug)]
struct Shown;

impl Shown {
    fn paths(tree: &Tree) -> Vec<Location> {
        tree.held().map(|held| held.path).collect()
    }

    fn read(tree: &Tree, relative: &Location) -> Option<Text> {
        tree.held().find(|held| &held.path == relative).map(|held| held.text)
    }
}

#[test]
fn a_derived_embedded_tree_holds_every_file_below_the_folder_it_names() {
    let tree = Held::tree();
    let held = [".embedded/held/deeper.txt", ".embedded/said.txt"].map(Location::from);
    let said = Shown::read(&tree, &Location::from(".embedded/said.txt"));
    let deeper = Shown::read(&tree, &Location::from(".embedded/held/deeper.txt"));
    assert_eq!(Shown::paths(&tree), held.to_vec());
    assert_eq!(said, Some(Text::new(String::from("a line the tree holds\n"))));
    assert_eq!(deeper, Some(Text::new(String::from("a line a folder below holds\n"))));
    assert_eq!(Shown::read(&tree, &Location::from(".embedded/absent.txt")), None);
}

#[test]
fn a_derived_embedded_tree_lists_the_folders_a_directory_holds() {
    let tree = Held::tree();
    let folders = tree.folders(&Location::from(".embedded"));
    assert_eq!(folders, BTreeSet::from([Location::from(".embedded/held"), Location::from(".embedded/said.txt")]));
}
