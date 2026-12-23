use file_ports::{Location, Text};
use scratch_ports::Scratch;
use test_failure::{Exit, Failed, Passed};

#[test]
fn every_scratch_is_a_directory_of_its_own_inside_another() -> Result<Exit, Failed> {
    let [one, other] = [Scratch::made()?, Scratch::made()?].map(|scratch| scratch.root());
    Passed::equal(&(one == other, one.parent() == other.parent(), one.parent().is_some()), &(false, true, true))
}

#[test]
fn a_scratch_places_files_in_the_folders_their_paths_name_and_replaces_one_already_there() -> Result<Exit, Failed> {
    let scratch = Scratch::made()?;
    let [deep, beside] = ["a/.b/c.txt", "a/d.txt"].map(Location::from);
    let placed = |path: &Location| scratch.holding(path, &Text::from("held"));
    let shown = [placed(&deep)?, placed(&beside)?, placed(&deep)?];
    Passed::equal(&shown, &[&deep, &beside, &deep].map(|path| scratch.root().join(path)))
}
