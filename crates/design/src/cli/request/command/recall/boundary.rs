use console_ports::Shown;
use design_messages::Said;
use digest_ports::{Digested, Hex};
use std::time::Duration;

use newtype::{Deserialize, Display, Newtype, Ours, Serialize, Wrapping};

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
    took: Millis,
}

#[derive(Newtype, Deserialize, Serialize, Display, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Millis(u64);

#[derive(Ours, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Record {
    search: Sought,
    cases: Count,
    injected: Count,
    bearing: Count,
    gold: Count,
    kept: Count,
    #[serde(default)]
    picked: Millis,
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
        let took = Duration::from(answers.took());
        let Parts { kept, unread } = answers.parts();
        let gold = stop.gold(history);
        Scored {
            gold: Count::new(gold.len()),
            kept: Count::new(gold.iter().filter(|uuid| kept.contains(**uuid)).count()),
            injected: Count::new(kept.len()),
            bearing,
            unread: unread.plus(judging),
            took: Millis(took.as_secs().saturating_mul(1000).saturating_add(u64::from(took.subsec_millis()))),
        }
    }
}

impl Millis {
    fn median(mut taken: Vec<Millis>) -> Millis {
        taken.sort();
        let middle = taken.len() / 2;
        let upper = taken.get(middle).copied().unwrap_or_default();
        let lower =
            middle.checked_sub(1).filter(|_below| taken.len().is_multiple_of(2)).and_then(|below| taken.get(below));
        lower.map_or(upper, |low| Millis(low.0.saturating_add(upper.0) / 2))
    }
}

impl Record {
    const SEARCH: [&'static str; 7] = [
        include_str!("../hook/answers.rs"),
        include_str!("../hook/answers/boundary.rs"),
        include_str!("../hook/tree.rs"),
        include_str!("../hook/tree/boundary.rs"),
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
            injected: sum(|each| each.injected),
            bearing: sum(|each| each.bearing),
            gold: sum(|each| each.gold),
            kept: sum(|each| each.kept),
            picked: Millis::median(scored.iter().map(|each| each.took).collect()),
            unread: scored.iter().fold(Unread::none(), |unread, each| unread.plus(each.unread)),
        }
    }

    pub fn measures(&self) -> Shown {
        let precision = Permille::of(self.bearing, self.injected);
        let kept = Permille::of(self.kept, self.gold);
        Shown::said(format!(
            "judged precision {precision} per mille: {} of {} passages shown over {} stops bear on their stop; kept \
             recall {kept} per mille of the old hook's {} injected passages, heuristic evidence only; median pick \
             {} ms",
            self.bearing, self.injected, self.cases, self.gold, self.picked
        ))
    }

    pub fn judged(&self) -> Verdict {
        let unread = self.unread.total();
        match (self.search == Record::digest(), unread.into_inner() == 0) {
            (false, _read) => Verdict::Stale(self.search.clone()),
            (true, false) => Verdict::Unread(unread),
            (true, true) => Verdict::Held,
        }
    }
}
