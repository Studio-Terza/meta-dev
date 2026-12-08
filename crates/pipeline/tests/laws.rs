use std::collections::{BTreeMap, BTreeSet};
use std::process::ExitCode;
use std::time::Duration;

use pipeline::{Limit, Measure, Verdict};
use test_failure::{Drawn, Failed, Passed};

#[test]
fn every_std_measure_has_an_identity_and_joins_associatively() -> Result<ExitCode, Failed> {
    let counts = Passed::always(&Drawn::<[usize; 3]>::any(), Laws::held);
    let sizes = Passed::always(&Drawn::<[u64; 3]>::any(), Laws::held);
    let spans = Passed::always(&Drawn::<[Duration; 3]>::any(), Laws::held);
    let lists = Passed::always(&Drawn::<[Vec<u8>; 3]>::any(), Laws::held);
    let sets = Passed::always(&Drawn::<[BTreeSet<u8>; 3]>::any(), Laws::held);
    let maps = Passed::always(&Drawn::<[BTreeMap<u8, usize>; 3]>::any(), Laws::held);
    Passed::all([counts, sizes, spans, lists, sets, maps])
}

#[test]
fn a_limit_passes_each_level_and_judges_only_what_lies_beyond_it() -> Result<ExitCode, Failed> {
    Passed::always(&Drawn::of((0..100_u8, 1..100_u8)), |(warn, gap)| {
        let limit = Limit::warned(warn, warn + gap);
        let judged = [warn, warn + 1, warn + gap, warn + gap + 1].map(|measured| limit.judged(&measured));
        Passed::equal(&judged, &[Verdict::Within, Verdict::Warned, Verdict::Warned, Verdict::Over])
    })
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
