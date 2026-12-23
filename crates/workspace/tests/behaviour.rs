use std::collections::BTreeMap;
use std::io;

use file_ports::{Bytes, Location, Text};
use lint_fixtures::LintFixtures;
use test_failure::{Failed, Passed};
use toml_derive::Configured;
use toml_ports::Configured;
use workspace::{Holding, Tree};

#[derive(Configured, Debug, serde::Deserialize)]
#[configured("files.toml")]
struct Files {
    library: Location,
    gone: Location,
    said: Text,
    undecoded: Bytes,
    given: Location,
    root: Location,
    unfound: Text,
}

#[test]
fn every_lint_fixture_is_read_from_its_workspace_as_its_golden_says() -> Result<Passed, Failed> {
    LintFixtures::checked()
}

#[test]
fn a_holding_keeps_the_text_of_every_file_it_is_handed_and_passes_over_what_was_missing() -> Result<Passed, Failed> {
    let Files { library, gone, said, .. } = Files::configured()?;
    let missing = io::Error::from(io::ErrorKind::NotFound);
    let read = BTreeMap::from([(library.clone(), Ok(said.clone())), (gone.clone(), Err(missing.into()))]);
    let holding = Holding::from(BTreeMap::<Location, Text>::new()).added(read);
    Passed::all([Passed::equal(&holding.text(&library), &Some(&said)), Passed::equal(&holding.text(&gone), &None)])
}

#[test]
fn a_file_held_as_bytes_is_text_when_it_decodes_and_unread_when_it_does_not() -> Result<Passed, Failed> {
    let Files { library, gone, said, undecoded, .. } = Files::configured()?;
    let held = [(library.clone(), Bytes::from(&said)), (gone.clone(), undecoded)];
    let holding = Holding::from(BTreeMap::from(held));
    Passed::all([Passed::equal(&holding.text(&library), &Some(&said)), Passed::equal(&holding.text(&gone), &None)])
}

#[test]
fn a_tree_is_the_one_at_the_root_the_holding_was_canonicalised_for() -> Result<Passed, Failed> {
    let Files { library, said, given, root, unfound, .. } = Files::configured()?;
    let working = Location::default();
    let holding = || Holding::from(BTreeMap::from([(library.clone(), said.clone())]));
    let rooted = holding().rooted(&given, Ok(root));
    let read = |held: &Holding| Tree::of(held, &working, &given).map(|tree| tree.text(&library).cloned());
    let unread = read(&holding()).map_err(|unread| Text::told(&unread));
    Passed::all([Passed::equal(&read(&rooted)?, &Some(said.clone())), Passed::equal(&unread, &Err(unfound))])
}
