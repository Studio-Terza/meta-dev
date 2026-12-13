use console_ports::Shown;
use design_messages::Said;
use json_derive::Ours;
use pipeline::Measure;

use super::super::hook::answers::{Answers, Parts, Unread};
use super::slice::Stop;
use crate::cli::{Count, Missed, Permille};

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
    Unread(Missed),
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

impl Record {
    pub fn of(scored: &[Scored]) -> Record {
        let sum = |part: fn(&Scored) -> Count| Count::total(scored.iter().map(part));
        Record {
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
        match self.unread.missed() {
            Some(missed) => Verdict::Unread(missed),
            None => Verdict::Held,
        }
    }
}
