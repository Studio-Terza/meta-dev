use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Debug;

use number_ports::Count;
use pipeline::{Edges, Gathered, Limit, Measure, Stepping, Verdict, Walk};
use test_failure::{Drawn, Failed, Passed};

use self::Level::{Beyond, Blocked, Calm, Raised, Warned};
use self::Node::{Alone, Apart, Branch, Leaf, Root, Twig};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Node {
    Root,
    Branch,
    Leaf,
    Twig,
    Alone,
    Apart,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Level {
    Calm,
    Warned,
    Raised,
    Blocked,
    Beyond,
}

#[test]
fn every_std_measure_has_an_identity_and_joins_associatively() -> Result<Passed, Failed> {
    Passed::all([
        Passed::always(&Drawn::<(Count, Count, Count)>::any(), |(one, two, three)| Laws::held(one, two, three)),
        Passed::always(&Drawn::<(Vec<Count>, Vec<Count>, Vec<Count>)>::any(), |(one, two, three)| {
            Laws::held(one, two, three)
        }),
        Passed::always(&Drawn::<(BTreeSet<Count>, BTreeSet<Count>, BTreeSet<Count>)>::any(), |(one, two, three)| {
            Laws::held(one, two, three)
        }),
        Passed::always(
            &Drawn::<(BTreeMap<Count, Count>, BTreeMap<Count, Count>, BTreeMap<Count, Count>)>::any(),
            |(one, two, three)| Laws::held(one, two, three),
        ),
    ])
}

#[test]
fn a_graph_says_its_nodes_what_each_reaches_and_which_nodes_share_a_neighbourhood() -> Result<Passed, Failed> {
    let reaching: Edges<Node, Node> = Measure::total([
        Edges::edge(Root, Branch),
        Edges::edge(Root, Leaf),
        Edges::edge(Branch, Leaf),
        Edges::node(Alone),
    ]);
    let crowded = reaching.clone().crowded();
    let shared = reaching.neighbourhoods();
    let alone: Edges<Node, Node> = Edges::node(Alone);
    Passed::all([
        Passed::equal(&reaching.nodes().copied().collect::<Vec<Node>>(), &vec![Root, Branch, Alone]),
        Passed::equal(&reaching.targets(&Root).cloned(), &Some(BTreeSet::from([Branch, Leaf]))),
        Passed::equal(&reaching.targets(&Alone).cloned(), &Some(BTreeSet::new())),
        Passed::equal(&reaching.targets(&Leaf).cloned(), &None),
        Passed::equal(&reaching.reached().into_iter().copied().collect::<Vec<Node>>(), &vec![Branch, Leaf]),
        Passed::equal(&crowded.nodes().copied().collect::<Vec<Node>>(), &vec![Root]),
        Passed::equal(&shared.targets(&BTreeSet::from([Leaf])).cloned(), &Some(BTreeSet::from([Branch]))),
        Passed::equal(&shared.targets(&BTreeSet::from([Branch, Leaf])).cloned(), &Some(BTreeSet::from([Root]))),
        Passed::equal(&Edges::<Node, Node>::default().nodes().next(), &None),
        Passed::equal(
            &alone.clone().joined(Edges::edge(Alone, Apart)),
            &Measure::total([alone, Edges::edge(Alone, Apart)]),
        ),
    ])
}

#[test]
fn a_tree_of_parents_names_every_ancestor_and_every_node_a_start_reaches() -> Result<Passed, Failed> {
    let parents: Edges<Node, Node> =
        Measure::total([Edges::edge(Twig, Branch), Edges::edge(Branch, Root), Edges::edge(Leaf, Root)]);
    let reached = |start: Node| {
        let known = parents.reachable([&start]);
        known.into_iter().copied().collect::<Vec<Node>>()
    };
    Passed::all([
        Passed::equal(&parents.ancestors(&Twig).into_iter().copied().collect::<Vec<Node>>(), &vec![Branch, Root]),
        Passed::equal(&parents.ancestors(&Root).into_iter().copied().collect::<Vec<Node>>(), &Vec::new()),
        Passed::equal(&reached(Twig), &vec![Root, Branch, Twig]),
        Passed::equal(&reached(Root), &vec![Root]),
        Passed::equal(&reached(Apart), &vec![Apart]),
    ])
}

#[test]
fn a_limit_passes_each_level_and_judges_only_what_lies_beyond_it() -> Result<Passed, Failed> {
    let judged = [Some(Blocked), None].map(|block| {
        let limit = Limit::warned(Warned, block);
        [Calm, Warned, Raised, Blocked, Beyond].map(|measured| limit.judged(&measured))
    });
    let [within, warned, over] = [Verdict::Within, Verdict::Warned, Verdict::Over];
    Passed::equal(&judged, &[[within, within, warned, warned, over], [within, within, warned, warned, warned]])
}

#[test]
fn a_measure_totals_a_sequence_as_joining_it_from_the_left_does() -> Result<Passed, Failed> {
    Passed::all([
        Passed::always(&Drawn::<(Count, Count, Count)>::any(), |(one, two, three)| Totals::held(one, two, three)),
        Passed::always(&Drawn::<(Vec<Count>, Vec<Count>, Vec<Count>)>::any(), |(one, two, three)| {
            Totals::held(one, two, three)
        }),
        Passed::always(&Drawn::<(BTreeSet<Count>, BTreeSet<Count>, BTreeSet<Count>)>::any(), |(one, two, three)| {
            Totals::held(one, two, three)
        }),
        Passed::always(
            &Drawn::<(BTreeMap<Count, Count>, BTreeMap<Count, Count>, BTreeMap<Count, Count>)>::any(),
            |(one, two, three)| Totals::held(one, two, three),
        ),
        Passed::always(&Drawn::<(Option<Count>, Option<Count>, Option<Count>)>::any(), |(one, two, three)| {
            Totals::held(one, two, three)
        }),
    ])
}

#[test]
fn a_later_choice_joins_over_an_earlier_one() -> Result<Passed, Failed> {
    Passed::always(&Drawn::<(Option<Count>, Option<Count>)>::any(), |(earlier, later)| {
        let joined = earlier.joined(later);
        Passed::equal(&joined, &later.or(earlier))
    })
}

#[test]
fn a_gathered_sequence_reads_as_the_chunks_it_gathered_in_order() -> Result<Passed, Failed> {
    Passed::always(&Drawn::<Vec<Vec<Count>>>::any(), |chunks| {
        let mut gathered = Gathered::default();
        let _held = Count::of(chunks.iter().map(|chunk| gathered.gathering(chunk.clone())));
        let seen: Vec<Count> = gathered.iter().copied().collect();
        let read: Vec<Count> = gathered.into_iter().collect();
        let held: Vec<Count> = chunks.into_iter().flatten().collect();
        Passed::all([Passed::equal(&read, &held), Passed::equal(&seen, &held)])
    })
}

#[test]
fn gathering_a_chunk_reads_as_joining_the_sequence_it_holds() -> Result<Passed, Failed> {
    Passed::always(&Drawn::<(Vec<Count>, Vec<Count>)>::any(), |(first, second)| {
        let mut gathering: Gathered<Count> = first.clone().into_iter().collect();
        gathering.gathering(second.clone());
        let held: Gathered<Count> = first.into_iter().collect();
        let joined = held.joined(second.into_iter().collect());
        let read: Vec<Count> = gathering.into_iter().collect();
        Passed::equal(&read, &joined.into_iter().collect::<Vec<Count>>())
    })
}

#[test]
fn a_walk_steps_its_state_over_every_item_in_order() -> Result<Passed, Failed> {
    Passed::always(&Drawn::<Vec<Count>>::any(), |items| {
        let walked = Walk::stepped(Reading::default(), items.clone());
        Passed::equal(&walked.read, &items)
    })
}

#[derive(Debug, Default, PartialEq)]
struct Reading {
    read: Vec<Count>,
}

impl Stepping for Reading {
    type Item = Count;

    fn stepped(self, item: Count) -> Reading {
        Reading { read: self.read.into_iter().chain([item]).collect() }
    }
}

#[derive(Debug)]
struct Totals;

impl Totals {
    fn held<Measured: Measure + Clone + PartialEq + Debug>(
        first: Measured,
        second: Measured,
        third: Measured,
    ) -> Result<Passed, Failed> {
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
    fn held<Measured: Measure + Default + Clone + PartialEq + Debug>(
        first: Measured,
        second: Measured,
        third: Measured,
    ) -> Result<Passed, Failed> {
        let identity = [Measured::default().joined(first.clone()), first.clone().joined(Measured::default())];
        let grouped = first.clone().joined(second.clone()).joined(third.clone());
        Passed::all([
            Passed::equal(&identity, &[first.clone(), first.clone()]),
            Passed::equal(&grouped, &first.joined(second.joined(third))),
        ])
    }
}
