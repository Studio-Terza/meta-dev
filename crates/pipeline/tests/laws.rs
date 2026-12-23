use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Debug;

use pipeline::{Edges, Gathered, Limit, Measure, Stepping, Verdict, Walk};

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

#[derive(Debug, Default, PartialEq)]
struct Reading {
    read: Vec<Level>,
}

#[derive(Debug)]
struct Laws;

impl Stepping for Reading {
    type Item = Level;

    fn stepped(self, item: Level) -> Reading {
        Reading { read: self.read.into_iter().chain([item]).collect() }
    }
}

impl Level {
    fn runs() -> Vec<Vec<Level>> {
        vec![
            Vec::new(),
            vec![Calm],
            vec![Warned, Calm],
            vec![Calm, Raised, Calm],
            vec![Beyond, Blocked, Raised, Warned],
        ]
    }
}

impl Laws {
    fn held<Measured: Measure + Clone + PartialEq + Debug>(every: &[Measured]) {
        let pairs = every.iter().flat_map(|first| every.iter().map(move |second| [first, second]));
        let threes = pairs.flat_map(|[first, second]| every.iter().map(move |third| [first, second, third]));
        let joined = threes.map(|three| {
            let [one, two, three_joined] = [three, three, three].map(|held| held.map(Measured::clone));
            let [first, second, third] = one;
            let left = first.joined(second).joined(third);
            let [first_again, later, last] = two;
            let mut joining = first_again;
            joining.joining(later.joined(last));
            [joining, Measured::total(three_joined)].map(|other| assert_eq!(other, left))
        });
        assert!(joined.last().is_some());
        let beside = every.iter().map(|held| {
            [held.clone().joined(Measured::default()), Measured::default().joined(held.clone())]
                .map(|same| assert_eq!(same, *held))
        });
        assert!(beside.last().is_some());
    }
}

#[test]
fn every_std_measure_has_an_identity_joins_associatively_and_totals_as_it_joins() {
    let runs = Level::runs();
    let sets: Vec<BTreeSet<Level>> = runs.iter().map(|run| run.iter().copied().collect()).collect();
    let maps = runs.iter().map(|run| run.iter().map(|level| (*level, run.clone())).collect());
    Laws::held(&[None, Some(Calm), Some(Beyond)]);
    Laws::held(&maps.collect::<Vec<BTreeMap<Level, Vec<Level>>>>());
    Laws::held(&runs);
    Laws::held(&sets);
}

#[test]
fn a_later_choice_joins_over_an_earlier_one_and_a_key_joins_what_both_hold_there() {
    let [earlier, later] = [Calm, Beyond].map(|level| BTreeMap::from([(Root, vec![level])]));
    assert_eq!(Some(Calm).joined(Some(Beyond)), Some(Beyond));
    assert_eq!(earlier.joined(later), BTreeMap::from([(Root, vec![Calm, Beyond])]));
    assert_eq!(vec![Calm].joined(vec![Beyond]), [Calm, Beyond]);
    assert_eq!(BTreeSet::from([Calm]).joined(BTreeSet::from([Beyond])), BTreeSet::from([Calm, Beyond]));
}

#[test]
fn a_graph_says_its_nodes_what_each_reaches_and_which_nodes_share_a_neighbourhood() {
    let reaching: Edges<Node, Node> = Measure::total([
        Edges::edge(Root, Branch),
        Edges::edge(Root, Leaf),
        Edges::edge(Branch, Leaf),
        Edges::node(Alone),
    ]);
    let crowded = reaching.clone().crowded();
    let shared = reaching.neighbourhoods();
    let alone: Edges<Node, Node> = Edges::node(Alone);
    assert_eq!(reaching.nodes().collect::<Vec<&Node>>(), [&Root, &Branch, &Alone]);
    assert_eq!(reaching.targets(&Root), Some(&BTreeSet::from([Branch, Leaf])));
    assert_eq!(reaching.targets(&Alone), Some(&BTreeSet::new()));
    assert_eq!(reaching.targets(&Leaf), None);
    assert_eq!(reaching.reached().into_iter().collect::<Vec<&Node>>(), [&Branch, &Leaf]);
    assert_eq!(crowded.nodes().collect::<Vec<&Node>>(), [&Root]);
    assert_eq!(shared.targets(&BTreeSet::from([Leaf])), Some(&BTreeSet::from([Branch])));
    assert_eq!(shared.targets(&BTreeSet::from([Branch, Leaf])), Some(&BTreeSet::from([Root])));
    assert_eq!(Edges::<Node, Node>::default().nodes().next(), None);
    assert_eq!(alone.clone().joined(Edges::edge(Alone, Apart)), Measure::total([alone, Edges::edge(Alone, Apart)]));
}

#[test]
fn a_tree_of_parents_names_every_ancestor_and_every_node_a_start_reaches() {
    let parents: Edges<Node, Node> =
        Measure::total([Edges::edge(Twig, Branch), Edges::edge(Branch, Root), Edges::edge(Leaf, Root)]);
    let reached = |start: Node| parents.reachable([&start]).into_iter().copied().collect::<Vec<Node>>();
    assert_eq!(parents.ancestors(&Twig).into_iter().collect::<Vec<&Node>>(), [&Branch, &Root]);
    assert_eq!(parents.ancestors(&Root).into_iter().next(), None);
    assert_eq!([Twig, Root, Apart].map(reached), [vec![Root, Branch, Twig], vec![Root], vec![Apart]]);
}

#[test]
fn a_limit_passes_each_level_and_judges_only_what_lies_beyond_it() {
    let judged = [Some(Blocked), None].map(|block| {
        let limit = Limit::warned(Warned, block);
        [Calm, Warned, Raised, Blocked, Beyond].map(|measured| limit.judged(&measured))
    });
    let [within, warned, over] = [Verdict::Within, Verdict::Warned, Verdict::Over];
    assert_eq!(judged, [[within, within, warned, warned, over], [within, within, warned, warned, warned]]);
}

#[test]
fn a_gathered_sequence_reads_as_the_chunks_it_gathered_in_order() {
    let mut gathered = Gathered::default();
    let chunks = [Level::runs(), Level::runs(), Level::runs()].concat();
    assert_eq!(chunks.iter().map(|chunk| gathered.gathering(chunk.clone())).collect::<Vec<()>>().len(), chunks.len());
    let seen: Vec<Level> = gathered.iter().copied().collect();
    assert_eq!(seen, chunks.concat());
    assert_eq!(gathered.into_iter().collect::<Vec<Level>>(), seen);
}

#[test]
fn gathered_sequences_join_as_the_sequences_they_hold() {
    let runs = Level::runs();
    let pairs = runs.iter().flat_map(|first| runs.iter().map(move |second| (first, second)));
    let joined = pairs.clone().map(|(first, second)| {
        let [earlier, later] = [first, second].map(|run| run.iter().copied().collect::<Gathered<Level>>());
        earlier.joined(later).into_iter().collect::<Vec<Level>>()
    });
    let held = pairs.map(|(first, second)| [first.as_slice(), second.as_slice()].concat());
    assert_eq!(joined.collect::<Vec<Vec<Level>>>(), held.collect::<Vec<Vec<Level>>>());
}

#[test]
fn a_walk_steps_its_state_over_every_item_in_order() {
    let walked = Level::runs().into_iter().map(|run| Walk::stepped(Reading::default(), run).read);
    assert_eq!(walked.collect::<Vec<Vec<Level>>>(), Level::runs());
}
