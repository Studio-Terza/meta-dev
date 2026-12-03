use std::collections::{BTreeMap, BTreeSet};
use std::process::ExitCode;

use grammar::Grammar;
use grammar::lines::Lines;
use grammar::test_log::TestLine;
use test_failure::{Cases, Failed, Golden, Location, Passed, Pattern, Text};

const HOME: Option<&str> = option_env!("HOME");

#[test]
fn a_spelling_holds_its_law_exactly_when_what_it_reads_is_written_back_as_it_was() -> Result<ExitCode, Failed> {
    let padded = Passed::spelled::<u8>(Pattern::new("0[1-9]")).is_ok();
    let plain = Passed::spelled::<u8>(Pattern::new("[1-9]")).is_ok();
    let unread = Passed::read(Pattern::new("[a-z]{1,4}"), |_text| None).is_ok();
    let reread = Passed::read(Pattern::new("[a-z]{1,4}"), |text| Some(text.clone())).is_ok();
    let numbers = Passed::parsed(0..=u8::MAX).is_ok();
    let unequal = Passed::parsed(proptest::num::f32::QUIET_NAN).is_ok();
    Passed::equal(&(padded, plain, unread, reread, numbers, unequal), &(false, true, false, true, true, false))
}

#[test]
fn a_law_checks_the_same_varied_cases_on_every_run() -> Result<ExitCode, Failed> {
    let [first, again] = [Pattern::new("[a-z]{1,8}"); 2].map(Passed::samples);
    let varied = first.as_ref().map(|drawn| drawn.iter().collect::<BTreeSet<&Text>>().len() > 1);
    Passed::equal(&(varied, first == again), &(Ok(true), true))
}

#[test]
fn a_golden_holds_exactly_when_it_says_what_was_shown() -> Result<ExitCode, Failed> {
    let golden = Golden::embedded("recorded", Location::from("golden.txt"));
    Passed::equal(&(golden.checked("recorded").is_ok(), golden.checked("shown").is_ok()), &(true, false))
}

#[test]
fn a_differing_golden_is_marked_for_the_test_log_and_says_which_file_differs_and_what_was_shown()
-> Result<ExitCode, Failed> {
    let said = match Golden::embedded("recorded", Location::from("golden.txt")).checked("shown") {
        Ok(_held) => String::new(),
        Err(failure) => format!("{failure:?}"),
    };
    let first = Lines::from(said.as_str()).into_iter().next().unwrap_or_default();
    let marked = TestLine::read(&first);
    Passed::all([
        Passed::equal(&marked, &Some(TestLine::Differed)),
        Passed::equal(
            said.as_str(),
            "golden-differs\ngolden.txt differs from what was shown; record it with RECORD_GOLDENS=1 cargo test 2>&1 | cargo run -p golden-recorder:\nshown\n",
        ),
    ])
}

#[test]
fn a_golden_or_case_naming_a_directory_of_the_machine_running_it_is_refused() -> Result<ExitCode, Failed> {
    let home = HOME.ok_or("the build names its home")?;
    let shown = format!("answer = \"{home}/x\"\n");
    let checked = Golden::embedded(&shown, Location::from("cases.toml")).checked(&shown);
    let read = Cases::parsed::<BTreeMap<String, String>>(&shown, &Location::from("cases.toml"));
    Passed::equal(&(checked.is_err(), read.is_err()), &(true, true))
}

#[test]
fn a_path_holding_a_machine_directory_only_inside_its_own_names_is_shown() -> Result<ExitCode, Failed> {
    let home = HOME.ok_or("the build names its home")?;
    let padding = " ".repeat(home.len());
    let shown = format!("nested = /h{home}/x\nsibling = {home}-x\n{padding}{home}x\n");
    Golden::embedded(&shown, Location::from("golden.txt")).checked(&shown)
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
