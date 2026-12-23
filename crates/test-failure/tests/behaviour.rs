use std::collections::{BTreeMap, BTreeSet};

use file_ports::{Location, Text};
use grammar::Grammar;
use grammar::lines::Lines;
use grammar::test_log::TestLine;
use number_ports::Count;
use proptest::strategy::Strategy;
use test_failure::{Bound, Drawn, Failed, Golden, Nesting, Passed, Pattern, Runs, Tree, Trials};

#[derive(Debug)]
struct Held;

impl Held {
    fn tree(named: &Location, text: &Text) -> Tree {
        Tree::new(Location::default(), BTreeMap::from([(named.clone(), text.clone())]))
    }

    fn golden(named: &Location, text: &Text) -> Golden {
        Held::tree(named, text).golden(named)
    }
}

#[test]
fn a_spelling_holds_its_law_exactly_when_what_it_reads_is_written_back_as_it_was() -> Result<Passed, Failed> {
    let letters = Pattern::new(Text::from("[a-z]{1,4}"));
    let padded = Passed::spelled::<u8>(&Pattern::new(Text::from("0[1-9]"))).is_ok();
    let plain = Passed::spelled::<u8>(&Pattern::new(Text::from("[1-9]"))).is_ok();
    let unread = Passed::read(&letters, |_text| None).is_ok();
    let reread = Passed::read(&letters, |text| Some(text.clone())).is_ok();
    let numbers = Passed::parsed(&Drawn::of(0..=u8::MAX)).is_ok();
    let unequal = Passed::parsed(&Drawn::chosen(vec![f32::NAN])).is_ok();
    Passed::equal(&(padded, plain, unread, reread, numbers, unequal), &(false, true, false, true, true, false))
}

#[test]
fn drawn_values_compose_into_every_shape_they_name() -> Result<Passed, Failed> {
    let one = |value: u8| Drawn::chosen(vec![value]);
    let nesting = Nesting { depth: Bound::new(3), size: Bound::new(8), branch: Bound::new(2) };
    let seen = |drawn: Drawn<u8>| Ok::<BTreeSet<u8>, Failed>(drawn.samples()?.into_iter().collect());
    let four = one(4);
    let lengths: BTreeSet<usize> = one(7).many(Count::new(2)).samples()?.iter().map(Vec::len).collect();
    let maybe: BTreeSet<Option<u8>> = one(7).maybe().samples()?.into_iter().collect();
    let paired: BTreeSet<(u8, u8)> = Drawn::of((one(1), one(2))).samples()?.into_iter().collect();
    let nested = seen(one(0).nested(nesting, |inner| inner.mapped(|below| below.saturating_add(1))))?;
    Passed::all([
        Passed::equal(&seen(Drawn::chosen(vec![1, 2]))?, &BTreeSet::from([1, 2])),
        Passed::equal(&seen(Drawn::either(vec![one(1), one(2)]))?, &BTreeSet::from([1, 2])),
        Passed::equal(&seen(one(3).mapped(|three| three * 2))?, &BTreeSet::from([6])),
        Passed::equal(&[seen(four.clone())?, seen(four)?], &[BTreeSet::from([4]), BTreeSet::from([4])]),
        Passed::equal(&lengths, &BTreeSet::from([0, 1, 2])),
        Passed::equal(&maybe, &BTreeSet::from([None, Some(7)])),
        Passed::equal(&paired, &BTreeSet::from([(1, 2)])),
        Passed::equal(
            &(nested.first(), nested.len() > 1, nested.iter().all(|depth| *depth <= 3)),
            &(Some(&0), true, true),
        ),
    ])
}

#[test]
fn a_trial_runs_its_cases_fails_with_its_first_failing_case_and_refuses_a_generator_that_rarely_draws()
-> Result<Passed, Failed> {
    let never = |drawn: u8| Passed::equal(&drawn, &drawn.wrapping_add(1));
    let [unrun, run] = [0, 1].map(|runs| Drawn::<u8>::any().tried(Trials::Fresh(Runs::new(runs)), never).is_ok());
    let failing = Passed::always(&Drawn::of(0..10_u8), |drawn| Passed::equal(&(drawn < 5), &true));
    let rare = Drawn::of((0..u32::MAX).prop_filter("one in twenty", |drawn| drawn % 20 == 0));
    let refused = Passed::always(&rare, |drawn| Passed::found(Some(drawn)));
    Passed::all([
        Passed::equal(&(unrun, run), &(true, false)),
        Passed::equal(&(failing.is_err(), refused.is_err()), &(true, true)),
        Passed::always(&Drawn::<u8>::any(), |drawn| Passed::found(Some(drawn))),
    ])
}

#[test]
fn a_law_checks_the_same_varied_cases_on_every_run() -> Result<Passed, Failed> {
    let letters = Pattern::new(Text::from("[a-z]{1,8}"));
    let [first, again] = [&letters; 2].map(Passed::samples);
    let varied = first.as_ref().map(|drawn| drawn.iter().collect::<BTreeSet<&Text>>().len() > 1);
    Passed::equal(&(varied, first == again), &(Ok(true), true))
}

#[test]
fn an_embedded_tree_names_its_files_the_folders_under_a_directory_and_the_goldens_it_holds() -> Result<Passed, Failed> {
    let said = |named: &str, text: &str| (Location::from(named), Text::new(String::from(text)));
    let files =
        BTreeMap::from([said("a/one.txt", "first"), said("a/b/two.txt", "second"), said("c/three.txt", "third")]);
    let tree = Tree::new(Location::from("base"), files.clone());
    let folders = |named: &str| tree.folders(&Location::from(named));
    let kept = |held: &Tree| held.held().map(|one| (one.path, one.text)).collect::<BTreeMap<Location, Text>>();
    Passed::all([
        Passed::equal(&kept(&tree), &files),
        Passed::equal(&folders("a"), &BTreeSet::from([Location::from("a/one.txt"), Location::from("a/b")])),
        Passed::equal(&folders("c"), &BTreeSet::from([Location::from("c/three.txt")])),
        Passed::equal(&folders("z"), &BTreeSet::new()),
        Passed::equal(&kept(&Tree::new(Location::from("base"), BTreeMap::new())), &BTreeMap::new()),
        tree.golden(&Location::from("a/one.txt")).checked("first"),
        Passed::equal(&tree.golden(&Location::from("a/one.txt")).checked("second").is_err(), &true),
        tree.golden(&Location::from("nothing.txt")).checked(""),
    ])
}

#[test]
fn a_golden_holds_exactly_when_it_says_what_was_shown() -> Result<Passed, Failed> {
    let recorded = Held::golden(&Location::from("golden.txt"), &Text::new(String::from("recorded")));
    Passed::equal(&(recorded.checked("recorded").is_ok(), recorded.checked("shown").is_ok()), &(true, false))
}

#[test]
fn a_differing_golden_is_marked_for_the_test_log_and_says_which_file_differs_and_what_was_shown()
-> Result<Passed, Failed> {
    let recorded = Held::golden(&Location::from("golden.txt"), &Text::new(String::from("recorded")));
    let said = match recorded.checked("shown") {
        Ok(_held) => String::new(),
        Err(failure) => format!("{failure:?}"),
    };
    let first = Lines::from(&Text::told(&said)).into_iter().next().unwrap_or_default();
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
fn a_golden_or_case_naming_a_directory_of_the_machine_running_it_is_refused() -> Result<Passed, Failed> {
    let home = option_env!("HOME").ok_or("the build names its home")?;
    let shown = format!("answer = \"{home}/x\"\n");
    let named = Location::from("cases.toml");
    let cases = Held::tree(&named, &Text::new(shown.clone()));
    let checked = cases.golden(&named).checked(&shown);
    let read = cases.cases::<BTreeMap<String, String>>(&named);
    Passed::equal(&(checked.is_err(), read.is_err()), &(true, true))
}

#[test]
fn a_path_holding_a_machine_directory_only_inside_its_own_names_is_shown() -> Result<Passed, Failed> {
    let home = option_env!("HOME").ok_or("the build names its home")?;
    let padding = " ".repeat(home.len());
    let shown = format!("nested = /h{home}/x\nsibling = {home}-x\n{padding}{home}x\n");
    Held::golden(&Location::from("golden.txt"), &Text::new(shown.clone())).checked(&shown)
}

#[test]
fn each_check_passes_exactly_what_holds_and_all_needs_one_check() -> Result<Passed, Failed> {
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
