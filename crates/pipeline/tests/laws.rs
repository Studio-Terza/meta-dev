use std::collections::{BTreeMap, BTreeSet};
use std::process::ExitCode;

use pipeline::{Count, Measure};
use test_failure::{Drawn, Failed, Passed};

#[test]
fn every_std_measure_has_an_identity_and_joins_associatively() -> Result<ExitCode, Failed> {
    let counts = Passed::always(&Drawn::<[Vec<u8>; 3]>::any(), |things| Laws::held(things.map(Count::of)));
    let lists = Passed::always(&Drawn::<[Vec<u8>; 3]>::any(), Laws::held);
    let sets = Passed::always(&Drawn::<[BTreeSet<u8>; 3]>::any(), Laws::held);
    let maps = Passed::always(&Drawn::<[BTreeMap<u8, Vec<u8>>; 3]>::any(), Laws::held);
    Passed::all([counts, lists, sets, maps])
}

#[test]
fn a_count_is_written_and_read_as_the_number_of_things_it_counted() -> Result<ExitCode, Failed> {
    Passed::always(&Drawn::<u8>::any(), |things| {
        let held = Count::of(0..things);
        Passed::all([
            Passed::equal(&held.to_string(), &things.to_string()),
            Passed::equal(&things.to_string().parse::<Count>()?, &held),
        ])
    })
}

#[test]
fn a_measure_totals_a_sequence_as_joining_it_from_the_left_does() -> Result<ExitCode, Failed> {
    let counts = Passed::always(&Drawn::<[Vec<u8>; 3]>::any(), |things| Totals::held(things.map(Count::of)));
    let lists = Passed::always(&Drawn::<[Vec<u8>; 3]>::any(), Totals::held);
    let sets = Passed::always(&Drawn::<[BTreeSet<u8>; 3]>::any(), Totals::held);
    let maps = Passed::always(&Drawn::<[BTreeMap<u8, Vec<u8>>; 3]>::any(), Totals::held);
    Passed::all([counts, lists, sets, maps])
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
