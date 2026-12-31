use std::collections::BTreeMap;

use failure_derive::Embedded;
use file_ports::{Location, Text};

#[derive(Embedded)]
#[embedded(".embedded")]
struct Held;

#[test]
fn a_derived_embedded_tree_holds_every_file_below_the_folder_it_names() {
    let said = |named: &str, text: &str| (Location::from(named), Text::new(String::from(text)));
    let held = BTreeMap::from([
        said(".embedded/held/deeper.txt", "a line a folder below holds\n"),
        said(".embedded/said.txt", "a line the tree holds\n"),
    ]);
    assert_eq!(Held::files(), held);
}
