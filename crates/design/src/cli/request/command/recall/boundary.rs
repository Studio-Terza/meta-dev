use design_messages::Said;
use json_derive::Ours;
use pipeline::Measure;

use super::super::hook::answers::{Answers, Parts, Unread};
use super::slice::Stop;
use crate::cli::Missed;
use number_ports::{Count, Permille};

#[derive(Debug)]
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

#[derive(derive_more::Display, Debug)]
#[display(
    "judged precision {precision} per mille: {} of {} passages shown over {} stops bear on their stop; kept recall \
     {kept} per mille of the old hook's {} injected passages, heuristic evidence only",
    record.bearing, record.injected, record.cases, record.gold
)]
pub struct Measures<'record> {
    precision: Permille,
    kept: Permille,
    record: &'record Record,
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
            gold: Count::of(&gold),
            kept: Count::of(gold.iter().filter(|uuid| kept.contains(**uuid))),
            injected: Count::of(&kept),
            bearing,
            unread: unread.joined(judging),
        }
    }
}

impl Record {
    pub fn of(scored: &[Scored]) -> Record {
        let sum = |part: fn(&Scored) -> Count| Count::total(scored.iter().map(part));
        Record {
            cases: Count::of(scored),
            injected: sum(|each| each.injected),
            bearing: sum(|each| each.bearing),
            gold: sum(|each| each.gold),
            kept: sum(|each| each.kept),
            unread: Unread::total(scored.iter().map(|each| each.unread.clone())),
        }
    }

    pub fn measures(&self) -> Measures<'_> {
        let precision = Permille::of(self.bearing, self.injected);
        Measures { precision, kept: Permille::of(self.kept, self.gold), record: self }
    }

    pub fn judged(&self) -> Verdict {
        match self.unread.missed() {
            Some(missed) => Verdict::Unread(missed),
            None => Verdict::Held,
        }
    }
}
