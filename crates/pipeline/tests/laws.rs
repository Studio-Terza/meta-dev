use std::collections::{BTreeMap, BTreeSet};
use std::process::ExitCode;
use std::time::Duration;

use pipeline::{Edges, Gathered, Limit, Measure, Stepping, Verdict, Walk};
use test_failure::{Drawn, Failed, Passed};

#[test]
fn every_std_measure_has_an_identity_and_joins_associatively() -> Result<ExitCode, Failed> {
    let unsaturated =
        Drawn::of((0..1_000_i64, 0..1_000_i64, 0..1_000_i64)).mapped(|(first, second, third)| [first, second, third]);
    let whole = Passed::always(&unsaturated, Laws::held);
    let counts = Passed::always(&Drawn::<[usize; 3]>::any(), Laws::held);
    let sizes = Passed::always(&Drawn::<[u64; 3]>::any(), Laws::held);
    let spans = Passed::always(&Drawn::<[Duration; 3]>::any(), Laws::held);
    let lists = Passed::always(&Drawn::<[Vec<u8>; 3]>::any(), Laws::held);
    let sets = Passed::always(&Drawn::<[BTreeSet<u8>; 3]>::any(), Laws::held);
    let maps = Passed::always(&Drawn::<[BTreeMap<u8, usize>; 3]>::any(), Laws::held);
    Passed::all([whole, counts, sizes, spans, lists, sets, maps])
}

#[test]
fn a_graph_says_its_nodes_what_each_reaches_and_which_nodes_share_a_neighbourhood() -> Result<ExitCode, Failed> {
    let reaching: Edges<u8, u8> =
        Measure::total([Edges::edge(1, 2), Edges::edge(1, 3), Edges::edge(2, 3), Edges::node(5)]);
    let crowded = reaching.clone().crowded();
    let shared = reaching.neighbourhoods();
    let alone: Edges<u8, u8> = Edges::node(5);
    Passed::all([
        Passed::equal(&reaching.nodes().copied().collect::<Vec<u8>>(), &vec![1, 2, 5]),
        Passed::equal(&reaching.targets(&1).cloned(), &Some(BTreeSet::from([2, 3]))),
        Passed::equal(&reaching.targets(&5).cloned(), &Some(BTreeSet::new())),
        Passed::equal(&reaching.targets(&3).cloned(), &None),
        Passed::equal(&reaching.reached().into_iter().copied().collect::<Vec<u8>>(), &vec![2, 3]),
        Passed::equal(&crowded.nodes().copied().collect::<Vec<u8>>(), &vec![1]),
        Passed::equal(&shared.targets(&BTreeSet::from([3])).cloned(), &Some(BTreeSet::from([2]))),
        Passed::equal(&shared.targets(&BTreeSet::from([2, 3])).cloned(), &Some(BTreeSet::from([1]))),
        Passed::equal(&Edges::<u8, u8>::default().nodes().count(), &0),
        Passed::equal(&alone.clone().joined(Edges::edge(5, 6)), &Measure::total([alone, Edges::edge(5, 6)])),
    ])
}

#[test]
fn a_tree_of_parents_names_every_ancestor_and_every_node_a_start_reaches() -> Result<ExitCode, Failed> {
    let parents: Edges<u8, u8> = Measure::total([Edges::edge(4, 2), Edges::edge(2, 1), Edges::edge(3, 1)]);
    let reached = |start: u8| {
        let known = parents.reachable([&start]);
        known.into_iter().copied().collect::<Vec<u8>>()
    };
    Passed::all([
        Passed::equal(&parents.ancestors(&4).into_iter().copied().collect::<Vec<u8>>(), &vec![2, 1]),
        Passed::equal(&parents.ancestors(&1).into_iter().copied().collect::<Vec<u8>>(), &Vec::new()),
        Passed::equal(&reached(4), &vec![1, 2, 4]),
        Passed::equal(&reached(1), &vec![1]),
        Passed::equal(&reached(9), &vec![9]),
    ])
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
    let counts = Passed::always(&Drawn::<[usize; 3]>::any(), Totals::held);
    let lists = Passed::always(&Drawn::<[Vec<u8>; 3]>::any(), Totals::held);
    let sets = Passed::always(&Drawn::<[BTreeSet<u8>; 3]>::any(), Totals::held);
    let maps = Passed::always(&Drawn::<[BTreeMap<u8, usize>; 3]>::any(), Totals::held);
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
fn a_gathered_sequence_reads_as_the_chunks_it_gathered_in_order() -> Result<ExitCode, Failed> {
    Passed::always(&Drawn::<Vec<Vec<u8>>>::any(), |chunks| {
        let mut gathered = Gathered::default();
        let _held: usize = chunks.iter().map(|chunk| gathered.gathering(chunk.clone())).count();
        let seen: Vec<u8> = gathered.iter().copied().collect();
        let read: Vec<u8> = gathered.into_iter().collect();
        let held: Vec<u8> = chunks.into_iter().flatten().collect();
        Passed::all([Passed::equal(&read, &held), Passed::equal(&seen, &held)])
    })
}

#[test]
fn gathering_a_chunk_reads_as_joining_the_sequence_it_holds() -> Result<ExitCode, Failed> {
    Passed::always(&Drawn::<(Vec<u8>, Vec<u8>)>::any(), |(first, second)| {
        let mut gathering: Gathered<u8> = first.clone().into_iter().collect();
        gathering.gathering(second.clone());
        let held: Gathered<u8> = first.into_iter().collect();
        let joined = held.joined(second.into_iter().collect());
        let read: Vec<u8> = gathering.into_iter().collect();
        Passed::equal(&read, &joined.into_iter().collect::<Vec<u8>>())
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
