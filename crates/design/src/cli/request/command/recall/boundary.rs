use console_ports::Shown;
use design_messages::Said;
use digest_ports::Digested;
use newtype::{Ours, Wrapping};
use pipeline::Measure;

use super::super::hook::answers::{Answers, Parts, Unread};
use super::slice::Stop;
use crate::cli::{Count, Permille, Sought};

#[derive(Debug, Clone, Copy)]
pub struct Scored {
    gold: Count,
    kept: Count,
    injected: Count,
    bearing: Count,
    unread: Unread,
}

#[derive(Ours, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Record {
    search: Sought,
    cases: Count,
    injected: Count,
    bearing: Count,
    gold: Count,
    kept: Count,
    unread: Unread,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Verdict {
    Held,
    Stale(Sought),
    Unread(Count),
}

impl Scored {
    pub fn of(stop: &Stop, history: &[Said], answers: Answers, bearing: Count, judging: Unread) -> Scored {
        let Parts { kept, unread } = answers.parts();
        let gold = stop.gold(history);
        Scored {
            gold: Count::new(gold.len()),
            kept: Count::new(gold.iter().filter(|uuid| kept.contains(**uuid)).count()),
            injected: Count::new(kept.len()),
            bearing,
            unread: unread.joined(judging),
        }
    }
}

#[derive(Debug)]
pub struct Search;

impl Search {
    const SEARCH: [&'static str; 8] = [
        include_str!("../../../../../../design-messages/src/owner_said/boundary.rs"),
        include_str!("../hook/answers.rs"),
        include_str!("../hook/answers/boundary.rs"),
        include_str!("../hook/tree.rs"),
        include_str!("../hook/tree/boundary.rs"),
        include_str!("../../../../../../claude-ports/src/lib.rs"),
        include_str!("slice.rs"),
        include_str!("../../../../../../transcript-ports/src/record/boundary/entry/voice.rs"),
    ];

    pub fn digest() -> Sought {
        Sought::new(Digested::of(Search::SEARCH.concat().as_bytes()).shown())
    }
}

impl Record {
    pub fn of(scored: &[Scored]) -> Record {
        let sum = |part: fn(&Scored) -> Count| Count::total(scored.iter().map(part));
        Record {
            search: Search::digest(),
            cases: Count::new(scored.len()),
            injected: sum(|each| each.injected),
            bearing: sum(|each| each.bearing),
            gold: sum(|each| each.gold),
            kept: sum(|each| each.kept),
            unread: Unread::total(scored.iter().map(|each| each.unread)),
        }
    }

    pub fn measures(&self) -> Shown {
        let precision = Permille::of(self.bearing, self.injected);
        let kept = Permille::of(self.kept, self.gold);
        Shown::said(format!(
            "judged precision {precision} per mille: {} of {} passages shown over {} stops bear on their stop; kept \
             recall {kept} per mille of the old hook's {} injected passages, heuristic evidence only",
            self.bearing, self.injected, self.cases, self.gold
        ))
    }

    pub fn judged(&self) -> Verdict {
        let unread = self.unread.summed();
        match (self.search == Search::digest(), *unread.inner() == 0) {
            (false, _read) => Verdict::Stale(self.search.clone()),
            (true, false) => Verdict::Unread(unread),
            (true, true) => Verdict::Held,
        }
    }
}
