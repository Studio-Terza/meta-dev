use std::collections::BTreeMap;
use std::fs;
use std::process::ExitCode;

use tempfile::TempDir;
use test_failure::{Cases, Failed, Golden, Passed};

#[test]
fn a_golden_holds_exactly_when_its_file_ends_up_saying_what_was_shown() -> Result<ExitCode, Failed> {
    let directory = TempDir::new()?;
    let path = directory.path().join("golden.txt");
    fs::write(&path, "recorded")?;
    let held = Golden::at(directory.path(), "golden.txt").checked("shown");
    Passed::equal(&held.is_ok(), &(fs::read_to_string(&path)? == "shown"))
}

#[test]
fn a_golden_or_case_naming_a_directory_of_the_machine_running_it_is_refused() -> Result<ExitCode, Failed> {
    let directory = TempDir::new()?;
    let shown = format!("answer = {:?}\n", directory.path().join("x"));
    let path = directory.path().join("cases.toml");
    fs::write(&path, &shown)?;
    let checked = Golden::at(directory.path(), "cases.toml").checked(&shown);
    let read = Cases::read::<BTreeMap<String, String>>(&path);
    Passed::when(checked.is_err() && read.is_err())
}

#[test]
fn each_check_passes_exactly_what_holds_and_all_needs_one_check() -> Result<ExitCode, Failed> {
    let refused: Result<u8, &str> = Err("refused");
    let verdicts = [
        Passed::equal(&1_u8, &1_u8),
        Passed::equal(&1_u8, &2_u8),
        Passed::when(true),
        Passed::when(false),
        Passed::succeeded(Ok::<u8, &str>(1)),
        Passed::succeeded(refused),
        Passed::all([Passed::when(true)]),
        Passed::all([Passed::when(true), Passed::when(false)]),
        Passed::all([]),
    ]
    .map(|verdict| verdict.is_ok());
    assert_eq!(verdicts, [true, false, true, false, true, false, true, false, false]);
    Passed::succeeded(Ok::<_, &str>(verdicts))
}
