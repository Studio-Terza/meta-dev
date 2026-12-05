use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use pipeline::{Limit, Measure, Verdict, Weighed};
use proptest::prelude::*;
use proptest::test_runner::{Config, RngSeed};

proptest! {
    #![proptest_config(Config { failure_persistence: None, rng_seed: RngSeed::Fixed(0), ..Config::default() })]
    #[test]
    fn every_std_measure_has_an_identity_and_joins_associatively(
        [count, more, most] in any::<[usize; 3]>(),
        [size, larger, largest] in any::<[u64; 3]>(),
        [span, longer, longest] in any::<[Duration; 3]>(),
        [list, appended, extended] in any::<[Vec<u8>; 3]>(),
        [set, joined, widest] in any::<[BTreeSet<u8>; 3]>(),
        [map, merged, fullest] in any::<[BTreeMap<u8, usize>; 3]>(),
    ) {
        prop_assert_eq!([usize::default().joined(count), count.joined(usize::default())], [count, count]);
        prop_assert_eq!(count.joined(more).joined(most), count.joined(more.joined(most)));
        prop_assert_eq!([u64::default().joined(size), size.joined(u64::default())], [size, size]);
        prop_assert_eq!(size.joined(larger).joined(largest), size.joined(larger.joined(largest)));
        prop_assert_eq!([Duration::default().joined(span), span.joined(Duration::default())], [span, span]);
        prop_assert_eq!(span.joined(longer).joined(longest), span.joined(longer.joined(longest)));
        prop_assert_eq!([Vec::default().joined(list.clone()), list.clone().joined(Vec::default())], [list.clone(), list.clone()]);
        prop_assert_eq!(list.clone().joined(appended.clone()).joined(extended.clone()), list.joined(appended.joined(extended)));
        prop_assert_eq!([BTreeSet::default().joined(set.clone()), set.clone().joined(BTreeSet::default())], [set.clone(), set.clone()]);
        prop_assert_eq!(set.clone().joined(joined.clone()).joined(widest.clone()), set.joined(joined.joined(widest)));
        prop_assert_eq!([BTreeMap::default().joined(map.clone()), map.clone().joined(BTreeMap::default())], [map.clone(), map.clone()]);
        prop_assert_eq!(map.clone().joined(merged.clone()).joined(fullest.clone()), map.joined(merged.joined(fullest)));
    }

    #[test]
    fn a_limit_passes_each_level_and_judges_only_what_lies_beyond_it(warn in 0..100_u8, gap in 1..100_u8) {
        let limit = Limit::warned(warn, warn + gap);
        let judged = [warn, warn + 1, warn + gap, warn + gap + 1].map(|measured| limit.judged(&measured));
        prop_assert_eq!(judged, [Verdict::Within, Verdict::Warned, Verdict::Warned, Verdict::Over]);
    }

    #[test]
    fn slicing_keeps_order_and_each_slice_within_its_limit_and_starts_a_slice_only_when_the_last_would_pass_it(
        sizes in prop::collection::vec(1..40_usize, 0..30),
        most in 1..60_usize,
    ) {
        let limit = Limit::at(most);
        let sliced = limit.sliced(sizes.iter().copied().enumerate().map(|(at, size)| Weighed { item: (at, size), measure: size }));
        let kept: Vec<(usize, usize)> = sliced.iter().flatten().copied().collect();
        let held: Vec<usize> = sliced.iter().map(|slice| slice.iter().map(|(_at, size)| size).sum()).collect();
        let lone = sliced.iter().zip(&held).filter(|(slice, total)| **total > most && slice.len() > 1).count();
        let opening = sliced.iter().skip(1).map(|slice| slice.first().map_or(0, |(_at, size)| *size));
        let early = opening.zip(&held).filter(|(size, total)| size + **total <= most).count();
        prop_assert_eq!(kept, sizes.into_iter().enumerate().collect::<Vec<_>>());
        prop_assert_eq!([lone, early, sliced.iter().filter(|slice| slice.is_empty()).count()], [0, 0, 0]);
    }

    #[test]
    fn a_history_within_its_limit_stays_one_slice(sizes in prop::collection::vec(0..10_usize, 1..30)) {
        let limit = Limit::at(sizes.iter().sum::<usize>());
        prop_assert_eq!(limit.sliced(sizes.iter().map(|size| Weighed { item: *size, measure: *size })), vec![sizes]);
    }
}
