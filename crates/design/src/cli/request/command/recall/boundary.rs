use std::collections::{BTreeMap, BTreeSet};

use design_messages::{Quote, Said};
use digest_ports::{Digested, Hex};
use newtype::{Ours, Wrapping};
use transcript_ports::{Body, Instant, Uuid};

use super::super::hook::answers::{Answers, Parts, Unread};
use super::super::hook::tree::Tree;
use super::slice::Stop;
use crate::cli::{Count, Permille, Sought};

#[derive(Debug, Clone, Copy)]
pub struct Scored {
    gold: Count,
    kept: Count,
    injected: Count,
    bearing: Count,
    unread: Count,
}

#[derive(Ours, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Record {
    search: Sought,
    cases: Count,
    gold: Count,
    kept: Count,
    injected: Count,
    bearing: Count,
    unread: Count,
}

#[derive(Debug)]
pub struct Showing {
    arm: Arm,
    at: Instant,
    said: Body,
    judged: Judged,
}

#[derive(Ours, Debug, Default, serde::Serialize)]
struct Judged {
    bearing: Vec<Quote>,
    beside: Vec<Quote>,
}

#[derive(Ours, Debug, serde::Serialize)]
pub struct Stopped {
    at: Instant,
    said: Body,
    brute: Judged,
    tree: Judged,
}

#[derive(Ours, Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Arm {
    Brute,
    Tree,
}

#[derive(Debug)]
pub struct Pass {
    pub opened: Opened,
    pub first: Stop,
    pub rest: Vec<Stop>,
}

#[derive(Clone, Copy, Debug)]
pub struct Opened {
    pub arm: Arm,
    pub partition: Count,
}

#[derive(Ours, Debug, serde::Serialize)]
pub struct Passed {
    arm: Arm,
    partition: Count,
    #[serde(flatten)]
    record: Record,
}

#[derive(Ours, Debug, serde::Serialize)]
pub struct Comparison {
    brute: Summed,
    tree: Summed,
    spread: Permille,
    ideals: Count,
    nodes: Count,
    passes: Vec<Passed>,
    stops: Vec<Stopped>,
}

#[derive(Ours, Debug, serde::Serialize)]
struct Summed {
    precision: Permille,
    bearing: Count,
    kept: Permille,
    shown: Count,
    share: Permille,
    unread: Count,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Verdict {
    Held(Permille),
    Stale(Sought),
    Unread(Count),
    Under(Permille),
}

impl Scored {
    pub fn of(stop: &Stop, history: &[Said], answers: Answers) -> Scored {
        let Parts { kept, unread } = answers.parts();
        let gold = stop.gold(history);
        Scored {
            gold: Count::new(gold.len()),
            kept: Count::new(gold.iter().filter(|uuid| kept.contains(**uuid)).count()),
            injected: Count::new(kept.len()),
            bearing: Count::new(0),
            unread: unread.failed(),
        }
    }
}

impl Scored {
    #[must_use]
    pub fn and(self, unread: Unread) -> Scored {
        Scored { unread: Count::new(self.unread.into_inner() + unread.failed().into_inner()), ..self }
    }

    #[must_use]
    pub fn judged(self, bearing: &BTreeSet<Uuid>) -> Scored {
        Scored { bearing: Count::new(bearing.len()), ..self }
    }
}

impl Showing {
    pub fn new(arm: Arm, stop: &Stop, quotes: Vec<Quote>, named: &BTreeSet<Uuid>) -> Showing {
        let (bearing, beside) = quotes.into_iter().partition(|quote| named.contains(AsRef::<Uuid>::as_ref(quote)));
        Showing { arm, at: stop.at().clone(), said: stop.said().clone(), judged: Judged { bearing, beside } }
    }
}

impl Stopped {
    fn side_by_side(showings: Vec<Showing>) -> Vec<Stopped> {
        let (brute, tree): (Vec<Showing>, Vec<Showing>) =
            showings.into_iter().partition(|showing| showing.arm == Arm::Brute);
        let mut trees: BTreeMap<Instant, Judged> =
            tree.into_iter().map(|showing| (showing.at, showing.judged)).collect();
        let mut stops: Vec<Stopped> = brute
            .into_iter()
            .map(|showing| Stopped {
                tree: trees.remove(&showing.at).unwrap_or_default(),
                at: showing.at,
                said: showing.said,
                brute: showing.judged,
            })
            .collect();
        stops.sort_by(|left, right| left.at.cmp(&right.at));
        stops
    }
}

impl Pass {
    const PARTITIONS: usize = 4;

    pub fn whole(arm: Arm, stops: &[Stop]) -> Vec<Pass> {
        Pass::new(Opened { arm, partition: Count::new(0) }, stops).into_iter().collect()
    }

    pub fn compared(stops: &[Stop]) -> Vec<Pass> {
        let partitions = (0..Pass::PARTITIONS).map(|partition| {
            let held = stops.iter().enumerate().filter(|(index, _stop)| index % Pass::PARTITIONS == partition);
            let mine: Vec<Stop> = held.map(|(_index, stop)| stop.clone()).collect();
            let order = match partition % 2 {
                0 => [Arm::Brute, Arm::Tree],
                _odd => [Arm::Tree, Arm::Brute],
            };
            order.map(|arm| Pass::new(Opened { arm, partition: Count::new(partition) }, &mine))
        });
        let mut passes: Vec<Pass> = partitions.flatten().flatten().collect();
        passes.reverse();
        passes
    }

    fn new(opened: Opened, stops: &[Stop]) -> Option<Pass> {
        let (first, later) = stops.split_first()?;
        Some(Pass { opened, first: first.clone(), rest: later.iter().rev().cloned().collect() })
    }
}

impl Passed {
    pub fn new(opened: Opened, scored: &[Scored]) -> Passed {
        Passed { arm: opened.arm, partition: opened.partition, record: Record::of(scored) }
    }

    pub fn record(self) -> Record {
        self.record
    }
}

impl Comparison {
    pub fn of(passes: Vec<Passed>, tree: &Tree, showings: Vec<Showing>) -> Comparison {
        let armed = |arm: Arm| passes.iter().filter(move |passed| passed.arm == arm).map(|passed| &passed.record);
        let brute = Summed::of(armed(Arm::Brute));
        let kept: Vec<Permille> = armed(Arm::Brute).map(|record| Permille::of(record.kept, record.gold)).collect();
        let spread = Comparison::deviation(&kept);
        let census = tree.census();
        Comparison {
            brute,
            tree: Summed::of(armed(Arm::Tree)),
            spread,
            ideals: census.ideals,
            nodes: census.nodes,
            passes,
            stops: Stopped::side_by_side(showings),
        }
    }

    fn deviation(values: &[Permille]) -> Permille {
        let count = values.len().max(1);
        let mean = values.iter().map(|value| value.into_inner()).sum::<usize>() / count;
        let squares: usize = values.iter().map(|value| value.into_inner().abs_diff(mean).pow(2)).sum();
        Permille::new((squares / count).isqrt())
    }
}

impl Summed {
    fn of<'record>(records: impl Iterator<Item = &'record Record>) -> Summed {
        let totals = records.fold([0_usize; 6], |[cases, gold, kept, injected, bearing, unread], record| {
            [
                cases + record.cases.into_inner(),
                gold + record.gold.into_inner(),
                kept + record.kept.into_inner(),
                injected + record.injected.into_inner(),
                bearing + record.bearing.into_inner(),
                unread + record.unread.into_inner(),
            ]
        });
        let [cases, gold, kept, injected, bearing, unread] = totals.map(Count::new);
        Summed {
            precision: Permille::of(bearing, injected),
            bearing,
            kept: Permille::of(kept, gold),
            shown: Count::new(injected.into_inner().checked_div(cases.into_inner()).unwrap_or_default()),
            share: Permille::of(kept, injected),
            unread,
        }
    }
}

impl Record {
    const SEARCH: [&'static str; 10] = [
        include_str!("../hook/answers.rs"),
        include_str!("../hook/answers/boundary.rs"),
        include_str!("../hook/brute.rs"),
        include_str!("../hook/brute/boundary.rs"),
        include_str!("../hook/tree.rs"),
        include_str!("../hook/tree/boundary.rs"),
        include_str!("../recall.rs"),
        include_str!("../../../../../../claude-ports/src/lib.rs"),
        include_str!("slice.rs"),
        include_str!("../../../../../../transcript-ports/src/record/boundary/entry/voice.rs"),
    ];

    pub fn digest() -> Sought {
        Sought::new(Hex::encoded(Digested::of(Record::SEARCH.concat().as_bytes()).bytes()))
    }

    pub fn of(scored: &[Scored]) -> Record {
        let sum = |part: fn(&Scored) -> Count| Count::new(scored.iter().map(|each| part(each).into_inner()).sum());
        Record {
            search: Record::digest(),
            cases: Count::new(scored.len()),
            gold: sum(|each| each.gold),
            kept: sum(|each| each.kept),
            injected: sum(|each| each.injected),
            bearing: sum(|each| each.bearing),
            unread: sum(|each| each.unread),
        }
    }

    pub fn judged(&self, floor: Permille) -> Verdict {
        let kept = Permille::of(self.kept, self.gold);
        let read = self.unread.into_inner() == 0;
        match (self.search == Record::digest(), read, kept >= floor) {
            (false, _read, _held) => Verdict::Stale(self.search.clone()),
            (true, false, _held) => Verdict::Unread(self.unread),
            (true, true, false) => Verdict::Under(kept),
            (true, true, true) => Verdict::Held(kept),
        }
    }
}
