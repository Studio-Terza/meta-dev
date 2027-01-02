use std::cell::RefCell;
use std::collections::BTreeSet;
use std::fmt::Debug;
use std::process::ExitCode;

use json_ports::Fields;
use proptest::strategy::Strategy;
use test_failure::{Cases, Drawn, Failed, Golden, Location, Passed, Trials};

const HOME: Option<&str> = option_env!("HOME");

#[test]
fn a_law_fails_with_its_first_failing_case_and_refuses_a_generator_that_rarely_draws() -> Result<ExitCode, Failed> {
    let never = |drawn: u8| Passed::equal(&drawn, &drawn.wrapping_add(1));
    let fresh = Drawn::<u8>::any().tried(Trials::Fresh, never);
    let failing = Passed::always(&Drawn::of(0..10_u8), |drawn| Passed::equal(&(drawn < 5), &true));
    let rare = Drawn::of((0..u32::MAX).prop_filter("one in twenty", |drawn| drawn % 20 == 0));
    let refused = Passed::always(&rare, |drawn| Passed::equal(&drawn, &drawn));
    let why = [
        "Test failed: 0 is not 1\n.\nminimal failing input: 0",
        "Test failed: false is not true\n.\nminimal failing input: 5",
        "Test aborted: Too many local rejects",
    ];
    Passed::all([
        Passed::equal(&[fresh, failing, refused], &why.map(|said| Err(Failed::from(said)))),
        Passed::always(&Drawn::<u8>::any(), |drawn| Passed::equal(&drawn, &drawn)),
    ])
}

#[test]
fn a_law_checks_the_same_varied_cases_on_every_run() -> Result<ExitCode, Failed> {
    let numbers = Drawn::<u8>::any();
    let [first, again] = [Seen::by(&numbers)?, Seen::by(&numbers)?];
    let varied = first.iter().collect::<BTreeSet<&u8>>().len() > 1;
    Passed::equal(&(varied, first == again), &(true, true))
}

#[derive(Debug)]
struct Seen;

impl Seen {
    fn by<Value: Debug + Clone + 'static>(drawn: &Drawn<Value>) -> Result<Vec<Value>, Failed> {
        let seen = RefCell::new(Vec::new());
        let kept = Passed::always(drawn, |value| {
            let before = seen.replace_with(|held| held.iter().cloned().chain([value]).collect());
            Passed::equal(&(before.len() + 1), &seen.borrow().len())
        });
        kept.map(|_kept| seen.into_inner())
    }
}

#[test]
fn a_differing_golden_is_marked_for_the_test_log_and_says_which_file_differs_and_what_was_shown()
-> Result<ExitCode, Failed> {
    let checked = Golden::new("recorded", Location::from("golden.txt")).checked("shown");
    let said = "golden-differs\ngolden.txt differs from what was shown; record it with RECORD_GOLDENS=1 cargo test 2>&1 | cargo run -p golden-recorder:\nshown\n";
    Passed::equal(&checked.map_err(|failed| format!("{failed:?}")), &Err(said.to_owned()))
}

#[test]
fn a_golden_or_case_naming_a_directory_of_the_machine_running_it_is_refused() -> Result<ExitCode, Failed> {
    let home = HOME.ok_or("the build names its home")?;
    let shown = format!("answer = \"{home}/x\"\n");
    let checked = Golden::new(&shown, Location::from("cases.toml")).checked(&shown);
    let read = Cases::parsed::<Fields>(&shown, &Location::from("cases.toml")).map(|_read| ExitCode::SUCCESS);
    let why = format!(
        "cases.toml shows {home}, a directory of the machine running the test; show paths relative to the test's own root"
    );
    let refused = || Err(Failed::from(&why));
    Passed::equal(&[checked, read], &[refused(), refused()])
}

#[test]
fn a_path_holding_a_machine_directory_only_inside_its_own_names_is_shown() -> Result<ExitCode, Failed> {
    let home = HOME.ok_or("the build names its home")?;
    let padding = " ".repeat(home.len());
    let shown = format!("nested = /h{home}/x\nsibling = {home}-x\n{padding}{home}x\n");
    Golden::new(&shown, Location::from("golden.txt")).checked(&shown)
}

#[test]
fn a_run_ends_with_what_it_said_or_its_error_and_then_its_exit_code() -> Result<ExitCode, Failed> {
    let [told, refused] = [Ok("told"), Err("refused")].map(Cases::ended);
    let [passed, failed] = [ExitCode::SUCCESS, ExitCode::FAILURE];
    Passed::all([
        Passed::equal(&told?.to_string(), &format!("told{passed:?}\n")),
        Passed::equal(&refused?.to_string(), &format!("refused\n{failed:?}\n")),
    ])
}

#[test]
fn each_check_passes_exactly_what_holds_and_all_needs_one_check() -> Result<ExitCode, Failed> {
    let refused = |why: &str| Err(Failed::from(why));
    assert_eq!(Passed::equal(&1_u8, &2_u8), refused("1 is not 2"));
    assert_eq!(Passed::all([Passed::equal(&1_u8, &1_u8), Passed::equal(&1_u8, &2_u8)]), refused("1 is not 2"));
    assert_eq!(Passed::all([]), refused("no check ran, so nothing passed"));
    Passed::all([Passed::equal(&1_u8, &1_u8), Passed::all([Passed::equal(&1_u8, &1_u8)])])
}
