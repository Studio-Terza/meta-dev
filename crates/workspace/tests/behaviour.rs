use std::collections::BTreeMap;
use std::io;

use file_ports::{Bytes, Location, Text};
use lint_fixtures::LintFixtures;
use test_failure::{Failed, Passed};
use workspace::{Holding, Tree};

const LIBRARY: &str = "held/src/lib.rs";
const GONE: &str = "held/src/gone.rs";
const SAID: &str = "pub struct Held;\n";
const UNDECODED: [u8; 2] = [0xf0, 0x9f];

#[test]
fn every_lint_fixture_is_read_from_its_workspace_as_its_golden_says() -> Result<Passed, Failed> {
    LintFixtures::checked()
}

#[test]
fn a_holding_keeps_the_text_of_every_file_it_is_handed_and_passes_over_what_was_missing() -> Result<Passed, Failed> {
    let [held, absent] = [LIBRARY, GONE].map(Location::from);
    let text = Text::from(SAID);
    let missing = io::Error::from(io::ErrorKind::NotFound);
    let read = BTreeMap::from([(held.clone(), Ok(text.clone())), (absent.clone(), Err(missing.into()))]);
    let holding = Holding::from(BTreeMap::<Location, Text>::new()).added(read);
    Passed::all([Passed::equal(&holding.text(&held), &Some(&text)), Passed::equal(&holding.text(&absent), &None)])
}

#[test]
fn a_file_held_as_bytes_is_text_when_it_decodes_and_unread_when_it_does_not() -> Result<Passed, Failed> {
    let [text, undecoded] = [LIBRARY, GONE].map(Location::from);
    let held = [(text.clone(), Bytes::from(SAID)), (undecoded.clone(), Bytes::new(UNDECODED.to_vec()))];
    let holding = Holding::from(BTreeMap::from(held));
    let said = Text::from(SAID);
    Passed::all([Passed::equal(&holding.text(&text), &Some(&said)), Passed::equal(&holding.text(&undecoded), &None)])
}

#[test]
fn a_tree_is_the_one_at_the_root_the_holding_was_canonicalised_for() -> Result<Passed, Failed> {
    let [working, given] = ["", "nowhere"].map(Location::from);
    let library = Location::from(LIBRARY);
    let holding = || Holding::from(BTreeMap::from([(library.clone(), Text::from(SAID))]));
    let rooted = holding().rooted(&given, Ok(Location::from("held")));
    let read = |held: &Holding| Tree::of(held, &working, &given).map(|tree| tree.text(&library).cloned());
    let unread = read(&holding()).map_err(|unfound| unfound.to_string());
    Passed::all([
        Passed::equal(&read(&rooted)?, &Some(Text::from(SAID))),
        Passed::equal(&unread, &Err("cannot read nowhere: entity not found".to_owned())),
    ])
}
