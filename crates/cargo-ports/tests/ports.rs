use cargo_ports::{Bearing, Mutants, Placed, Unit};
use file_ports::{Location, Text};
use machine::Spawn;
use number_ports::Count;

#[test]
fn a_timing_page_gives_each_unit_it_lists_with_how_long_it_took() {
    let listed = "<html>\nconst UNIT_DATA = [\n{\"name\": \"ci\", \"duration\": 2.5},\n{\"name\": \"lint\", \"duration\": 4}\n];\nconst CONCURRENCY = [\n];\n";
    let read = |page: &str| {
        let units = Unit::timed(&Text::from(page)).map_err(|unread| unread.to_string());
        units.map(|held| held.iter().map(|unit| format!("{} {}", unit.name, unit.duration)).collect::<Vec<String>>())
    };
    assert_eq!(read(listed), Ok(["ci 2.5", "lint 4"].map(String::from).to_vec()));
    assert_eq!(read("<html>\n"), Ok(Vec::new()));
    assert!(read("const UNIT_DATA = [\nnothing\n];\n").is_err());
}

#[test]
fn a_mutants_run_tests_one_package_s_slice_with_that_package_s_own_tests() {
    let spawned = |bearing| {
        let [output, package] = ["out", "ci"].map(Text::from);
        Spawn::from(Mutants { bearing, output, package, slice: Count::new(1), slices: Count::new(4) })
    };
    let [gate, sweep] = [Bearing::Gate, Bearing::Sweep].map(spawned);
    let given = |flag: &str| {
        let after = gate.arguments.iter().skip_while(|told| **told != Text::from(flag));
        after.skip(1).map(Text::to_string).next()
    };
    let told = ["--output", "--shard", "--package", "--test-package"].map(given);
    assert_eq!(gate.program, Text::from("cargo"));
    assert_eq!(told, ["out", "1/4", "ci", "ci"].map(|said| Some(String::from(said))));
    assert_eq!([&gate, &sweep].map(|spawn| spawn.arguments.contains(&Text::from("--iterate"))), [true, false]);
}

#[test]
fn what_a_mutants_run_leaves_is_placed_beside_its_outcomes() {
    let caught = Location::from(Placed::Caught);
    assert_eq!(caught.parent(), Some(Location::from(Placed::Mutants)));
    assert_eq!(Location::from(Placed::Outcomes), Location::from("outcomes.json"));
}
