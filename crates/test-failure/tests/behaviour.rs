use std::collections::BTreeMap;
use std::fs;
use std::process::ExitCode;

use console_ports::Shown;
use tempfile::TempDir;
use test_failure::{Cases, Failed, Fixture, Golden, Location, Manifest, Passed, Relative};

#[test]
fn a_golden_holds_exactly_when_its_file_ends_up_saying_what_was_shown() -> Result<ExitCode, Failed> {
    let directory = TempDir::new()?;
    let path = directory.path().join("golden.txt");
    fs::write(&path, "recorded")?;
    let fixture =
        Fixture::at(Manifest::new(Location::from(directory.path())), Relative::new(Location::from("golden.txt")));
    let held = Golden::of(fixture).checked("shown");
    Passed::equal(&held.is_ok(), &(fs::read_to_string(&path)? == "shown"))
}

#[test]
fn a_golden_or_case_naming_a_directory_of_the_machine_running_it_is_refused() -> Result<ExitCode, Failed> {
    let directory = TempDir::new()?;
    let shown = Shown::said(format_args!("answer = {:?}\n", directory.path().join("x")));
    let fixture =
        Fixture::at(Manifest::new(Location::from(directory.path())), Relative::new(Location::from("cases.toml")));
    let text: &str = shown.read();
    fs::write(directory.path().join("cases.toml"), text)?;
    let checked = Golden::of(fixture.clone()).checked(&shown);
    let read = Cases::read::<BTreeMap<String, String>>(&fixture);
    Passed::equal(&(checked.is_err(), read.is_err()), &(true, true))
}

#[test]
fn a_path_holding_a_machine_directory_only_inside_its_own_names_is_shown() -> Result<ExitCode, Failed> {
    let directory = TempDir::new()?;
    let root: Location = std::env::temp_dir().components().map(|part| part.as_os_str().to_owned()).collect();
    let padding = " ".repeat(root.as_os_str().len());
    let shown = format!("nested = /h{0}/x\nsibling = {0}-x\n{padding}{0}x\n", root.display());
    fs::write(directory.path().join("golden.txt"), &shown)?;
    let fixture =
        Fixture::at(Manifest::new(Location::from(directory.path())), Relative::new(Location::from("golden.txt")));
    Golden::of(fixture).checked(&shown)
}

#[test]
fn each_check_passes_exactly_what_holds_and_all_needs_one_check() -> Result<ExitCode, Failed> {
    let refused: Result<u8, &str> = Err("refused");
    let verdicts = [
        Passed::equal(&1_u8, &1_u8),
        Passed::equal(&1_u8, &2_u8),
        Passed::succeeded(Ok::<u8, &str>(1)),
        Passed::succeeded(refused),
        Passed::all([Passed::equal(&1_u8, &1_u8)]),
        Passed::all([Passed::equal(&1_u8, &1_u8), Passed::equal(&1_u8, &2_u8)]),
        Passed::all([]),
        Passed::found(Some(1_u8)),
        Passed::found(None::<u8>),
    ]
    .map(|verdict| verdict.is_ok());
    assert_eq!(verdicts, [true, false, true, false, true, false, false, true, false]);
    Passed::succeeded(Ok::<[bool; 9], &str>(verdicts))
}
