use std::collections::{BTreeMap, BTreeSet};
use std::process::ExitCode;
use std::time::Duration;

use pipeline::{Count, Limit, Measure, Stepping, Verdict, Walk};
use test_failure::{Drawn, Failed, Passed};

#[test]
fn every_std_measure_has_an_identity_and_joins_associatively() -> Result<ExitCode, Failed> {
    let counts = Passed::always(&Drawn::<[Vec<u8>; 3]>::any(), |things| Laws::held(things.map(Count::of)));
    let spans = Passed::always(&Drawn::<[Duration; 3]>::any(), Laws::held);
    let lists = Passed::always(&Drawn::<[Vec<u8>; 3]>::any(), Laws::held);
    let sets = Passed::always(&Drawn::<[BTreeSet<u8>; 3]>::any(), Laws::held);
    let maps = Passed::always(&Drawn::<[BTreeMap<u8, Vec<u8>>; 3]>::any(), Laws::held);
    Passed::all([counts, spans, lists, sets, maps])
}

#[test]
fn a_count_shared_out_leaves_no_thing_over_and_no_share_more_than_it_needs() -> Result<ExitCode, Failed> {
    let cases = Drawn::of((0..60_u8, 1..12_u8));
    Passed::always(&cases, |(things, shares)| {
        let [held, among] = [things, shares].map(|number| Count::of(0..number));
        let below: Vec<Count> = held.below().collect();
        let each = held.over(among);
        Passed::all([
            Passed::equal(&below, &(0..things).map(|number| Count::of(0..number)).collect::<Vec<Count>>()),
            Passed::equal(&(Count::total(vec![each; usize::from(shares)]) >= held), &true),
            Passed::equal(&each.below().all(|less| Count::total(vec![less; usize::from(shares)]) < held), &true),
            Passed::equal(&held.over(Count::default()), &held),
            Passed::equal(&held.to_string(), &things.to_string()),
            Passed::equal(&things.to_string().parse::<Count>()?, &held),
        ])
    })
}

#[test]
fn a_limit_passes_each_level_and_judges_only_what_lies_beyond_it() -> Result<ExitCode, Failed> {
    Passed::always(&Drawn::of((0..100_u8, 1..100_u8)), |(warn, gap)| {
        let limit = Limit::warned(warn, warn + gap);
        let judged = [warn, warn + 1, warn + gap, warn + gap + 1].map(|measured| limit.judged(&measured));
        Passed::equal(&judged, &[Verdict::Within, Verdict::Warned, Verdict::Warned, Verdict::Over])
    })
}

#[test]
fn a_measure_totals_a_sequence_as_joining_it_from_the_left_does() -> Result<ExitCode, Failed> {
    let counts = Passed::always(&Drawn::<[Vec<u8>; 3]>::any(), |things| Totals::held(things.map(Count::of)));
    let lists = Passed::always(&Drawn::<[Vec<u8>; 3]>::any(), Totals::held);
    let sets = Passed::always(&Drawn::<[BTreeSet<u8>; 3]>::any(), Totals::held);
    let maps = Passed::always(&Drawn::<[BTreeMap<u8, Vec<u8>>; 3]>::any(), Totals::held);
    let chosen = Passed::always(&Drawn::<[Option<u8>; 3]>::any(), Totals::held);
    Passed::all([counts, lists, sets, maps, chosen])
}

#[test]
fn a_later_choice_joins_over_an_earlier_one() -> Result<ExitCode, Failed> {
    Passed::always(&Drawn::<(Option<u8>, Option<u8>)>::any(), |(earlier, later)| {
        let joined = earlier.joined(later);
        Passed::equal(&joined, &later.or(earlier))
    })
}

#[test]
fn a_walk_steps_its_state_over_every_item_in_order() -> Result<ExitCode, Failed> {
    Passed::always(&Drawn::<Vec<Duration>>::any(), |items| {
        let walked = Walk::stepped(Reading::default(), items.clone());
        Passed::equal(&walked.read, &items)
    })
}

#[derive(Debug, Default, PartialEq)]
struct Reading {
    read: Vec<Duration>,
}

impl Stepping for Reading {
    type Item = Duration;

    fn stepped(self, item: Duration) -> Reading {
        Reading { read: self.read.into_iter().chain([item]).collect() }
    }
}

#[derive(Debug)]
struct Totals;

impl Totals {
    fn held<Measured: Measure + Clone + PartialEq + std::fmt::Debug>(
        [first, second, third]: [Measured; 3],
    ) -> Result<ExitCode, Failed> {
        let folded = first.clone().joined(second.clone()).joined(third.clone());
        let totalled = Measured::total([first.clone(), second.clone(), third.clone()]);
        let mut joining = first;
        joining.joining(second.joined(third));
        Passed::all([Passed::equal(&totalled, &folded), Passed::equal(&joining, &folded)])
    }
}

#[derive(Debug)]
struct Laws;

impl Laws {
    fn held<Measured: Measure + Default + Clone + PartialEq + std::fmt::Debug>(
        [first, second, third]: [Measured; 3],
    ) -> Result<ExitCode, Failed> {
        let identity = [Measured::default().joined(first.clone()), first.clone().joined(Measured::default())];
        let grouped = first.clone().joined(second.clone()).joined(third.clone());
        Passed::all([
            Passed::equal(&identity, &[first.clone(), first.clone()]),
            Passed::equal(&grouped, &first.joined(second.joined(third))),
        ])
    }
}
