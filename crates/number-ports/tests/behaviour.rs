use std::collections::BTreeMap;
use std::iter;

use number_ports::{Amount, Count, Ordinal, Permille, Unnumbered};
use pipeline::Measure;

#[test]
fn counts_join_without_passing_the_largest_count() {
    assert_eq!(Count::new(2).joined(Count::new(3)), Count::new(5));
    assert_eq!(Count::new(usize::MAX).joined(Count::new(1)), Count::new(usize::MAX));
    assert_eq!(Count::grouped(["a", "b", "a"]), BTreeMap::from([("a", Count::new(2)), ("b", Count::new(1))]));
}

#[test]
fn a_count_is_how_many_are_held_and_the_largest_number_stands_for_all_beyond_it() {
    assert_eq!(Count::of(["a", "b", "a"]), Count::new(3));
    assert_eq!([7, u128::MAX].map(Count::capped), [7, usize::MAX].map(Count::new));
    assert_eq!([7, usize::MAX].map(|counted| i64::from(Count::new(counted))), [7, i64::MAX]);
    assert_eq!(i64::from(Ordinal::past(Count::new(7))), 8);
}

#[test]
fn a_count_shared_among_some_rounds_up_and_among_none_stays_whole() {
    assert_eq!(Count::shared(Count::new(7), Count::new(2)), Count::new(4));
    assert_eq!(Count::shared(Count::new(6), Count::new(2)), Count::new(3));
    assert_eq!(Count::shared(Count::new(6), Count::new(0)), Count::new(6));
}

#[test]
fn a_count_beyond_the_earlier_ones_is_what_the_greatest_of_them_left() {
    let earlier = [Count::new(3), Count::new(5), Count::new(1)];
    assert_eq!(Count::new(9).beyond(earlier.into_iter()), Count::new(4));
    assert_eq!(Count::new(4).beyond(earlier.into_iter()), Count::new(0));
    assert_eq!(Count::new(4).beyond(iter::empty()), Count::new(4));
}

#[test]
fn a_count_places_what_a_list_holds_there() {
    assert_eq!(Count::new(3).each().collect::<Vec<Count>>(), [0, 1, 2].map(Count::new));
    assert_eq!(Count::new(1).held(&["a", "b"]), Some(&"b"));
    assert_eq!(Count::new(2).held(&["a", "b"]), None);
}

#[test]
fn a_list_parts_into_chunks_of_a_count_and_in_two_at_its_half() {
    assert_eq!(Count::new(2).chunked(&["a", "b", "c"]), [vec!["a", "b"], vec!["c"]]);
    assert_eq!(Count::new(0).chunked(&["a", "b"]), [vec!["a"], vec!["b"]]);
    assert_eq!(Count::half(Count::new(5)).chunked(&["a", "b", "c", "d", "e"]), [vec!["a", "b", "c"], vec!["d", "e"]]);
}

#[test]
fn an_amount_is_what_was_gained_less_what_was_lost() {
    assert_eq!(Amount::net(Count::new(5), Count::new(2)), Amount::new(3));
    assert_eq!(Amount::net(Count::new(2), Count::new(5)), Amount::new(-3));
}

#[test]
fn ordinals_count_from_the_first() {
    let three: Vec<Count> = Ordinal::every().take(3).map(Count::from).collect();
    assert_eq!(three, [1, 2, 3].map(Count::new));
    assert_eq!(
        Ordinal::default().next().next().earlier().map(Count::from).collect::<Vec<Count>>(),
        [1, 2].map(Count::new)
    );
    assert_eq!([0, 2].map(|earlier| Count::from(Ordinal::past(Count::new(earlier)))), [1, 3].map(Count::new));
}

#[test]
fn only_a_count_past_nothing_is_an_ordinal() {
    assert_eq!(Ordinal::try_from(Count::new(1)), Ok(Ordinal::default()));
    assert_eq!(Ordinal::try_from(Count::new(0)), Err(Unnumbered));
}

#[test]
fn numbers_read_from_their_digits_alone() {
    assert_eq!("12".parse(), Ok(Count::new(12)));
    assert_eq!("twelve".parse::<Count>(), Err(Unnumbered));
    assert_eq!("1".parse(), Ok(Ordinal::default()));
    assert_eq!("0".parse::<Ordinal>(), Err(Unnumbered));
}

#[test]
fn a_share_in_a_thousand_rounds_up_and_nothing_has_none() {
    assert_eq!(Permille::of(Count::new(1), Count::new(3)), Permille::new(334));
    assert_eq!(Permille::of(Count::new(0), Count::new(0)), Permille::new(0));
}
