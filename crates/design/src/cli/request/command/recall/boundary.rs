use console_ports::Shown;
use design_messages::Said;
use digest_ports::{Digested, Hex};
use newtype::{Ours, Wrapping};

use super::super::hook::answers::{Answers, Parts};
use super::slice::Stop;
use crate::cli::{Count, Permille, Sought};

#[derive(Debug, Clone, Copy)]
pub struct Scored {
    gold: Count,
    kept: Count,
    injected: Count,
    unread: Count,
}

#[derive(Ours, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Record {
    search: Sought,
    cases: Count,
    gold: Count,
    kept: Count,
    injected: Count,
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
            unread: unread.failed(),
        }
    }
}

impl Record {
    const SEARCH: [&'static str; 5] = [
        include_str!("../hook/answers.rs"),
        include_str!("../hook/answers/boundary.rs"),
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
            unread: sum(|each| each.unread),
        }
    }

    pub fn precision(&self) -> Shown {
        let share = Permille::of(self.kept, self.injected);
        Shown::said(format!(
            "gold share {share} per mille of {} passages shown over {} stops",
            self.injected, self.cases
        ))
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
