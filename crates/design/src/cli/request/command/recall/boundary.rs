use std::collections::BTreeSet;

use design_messages::Said;
use digest_ports::{Digested, Hex};
use file_ports::Text;
use grammar::lines::Lines;
use invariants::Ignoring;
use json_ports::Json;
use newtype::{Ours, Wrapping};
use transcript_ports::{Body, Instant, Uuid};

use super::super::hook::answers::{Answers, Parts};
use crate::cli::request::ignored::Ignored;
use crate::cli::{Count, Permille, Sought};

#[derive(Debug, serde::Deserialize)]
#[serde(tag = "type")]
enum Entry {
    #[serde(rename = "user")]
    User { message: Message, timestamp: Instant },
    #[serde(rename = "assistant")]
    Assistant { message: Message },
    #[serde(other)]
    Other,
}

#[derive(Debug, serde::Deserialize)]
struct Message {
    content: Content,
}

#[derive(Debug, serde::Deserialize)]
#[serde(untagged)]
enum Content {
    Said(Body),
    Blocks(Vec<Block>),
}

#[derive(Debug, serde::Deserialize)]
#[serde(tag = "type")]
enum Block {
    #[serde(rename = "text")]
    Text { text: Body },
    #[serde(other)]
    Other,
}

#[derive(Debug)]
pub struct Stop {
    said: Body,
    at: Instant,
    injected: Body,
}

#[derive(Debug, Default)]
pub struct Log {
    last: Option<Body>,
    stops: Vec<Stop>,
}

#[derive(Debug, Clone, Copy)]
pub struct Scored {
    gold: Count,
    shortlisted: Count,
    kept: Count,
    unread: Count,
}

#[derive(Ours, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Record {
    search: Sought,
    cases: Count,
    gold: Count,
    shortlisted: Count,
    kept: Count,
    unread: Count,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Verdict {
    Held(Permille),
    Stale(Sought),
    Unread(Count),
    Under(Permille),
}

impl Log {
    const INJECTED: &'static str = "Earlier owner words bearing on this:\n";
    const ESCAPED: &'static str = "Earlier owner words bearing on this:";
    const LEAD: &'static str = "\"type\":\"assistant\"";
    const EVERY: usize = 20;
    const OFFSET: usize = 1;

    pub fn read(log: &Text) -> Log {
        Lines::from(log.read())
            .into_iter()
            .filter(|line| line.contains(Log::ESCAPED) || line.contains(Log::LEAD))
            .filter_map(|line| Json::read::<Entry>(&line).ignoring(Ignored::Unlogged))
            .fold(Log::default(), Log::heard)
    }

    pub fn held_out(self, after: &Instant) -> Vec<Stop> {
        let placed = self.stops.into_iter().filter(|stop| stop.at > *after);
        let chosen = placed.enumerate().filter(|(index, _stop)| index.checked_rem(Log::EVERY) == Some(Log::OFFSET));
        chosen.map(|(_index, stop)| stop).collect()
    }

    fn heard(self, entry: Entry) -> Log {
        match entry {
            Entry::Assistant { message: Message { content: Content::Blocks(blocks) } } => {
                let texts: Vec<Body> = blocks
                    .into_iter()
                    .filter_map(|block| match block {
                        Block::Text { text } => Some(text),
                        Block::Other => None,
                    })
                    .collect();
                let joined = texts.iter().map(Body::to_string).reduce(|left, right| format!("{left}\n{right}"));
                let written = joined.and_then(|text| Body::try_new(text).ignoring(Ignored::Unlogged));
                Log { last: written.or(self.last), ..self }
            }
            Entry::User { message: Message { content: Content::Said(text) }, timestamp } => {
                self.injected(text, timestamp)
            }
            Entry::Assistant { .. } | Entry::User { .. } | Entry::Other => self,
        }
    }

    fn injected(mut self, text: Body, at: Instant) -> Log {
        let injected = Some(text).filter(|said| said.read().contains(Log::INJECTED));
        let stop = self.last.clone().zip(injected).map(|(said, quotes)| Stop { said, at, injected: quotes });
        self.stops.extend(stop);
        self
    }
}

impl Stop {
    pub fn said(&self) -> &Body {
        &self.said
    }

    pub fn before(&self, history: &[Said]) -> Vec<Said> {
        history.iter().filter(|said| AsRef::<Instant>::as_ref(*said) < &self.at).cloned().collect()
    }

    fn gold<'history>(&self, history: &'history [Said]) -> BTreeSet<&'history Uuid> {
        history
            .iter()
            .map(AsRef::<Uuid>::as_ref)
            .filter(|uuid| self.injected.read().contains(&format!("\n{uuid} ")))
            .collect()
    }
}

impl Scored {
    pub fn of(stop: &Stop, history: &[Said], answers: Answers) -> Scored {
        let Parts { kept, shortlisted, unread } = answers.parts();
        let gold = stop.gold(history);
        let within = |found: &BTreeSet<Uuid>| Count::new(gold.iter().filter(|uuid| found.contains(**uuid)).count());
        Scored {
            gold: Count::new(gold.len()),
            shortlisted: within(&shortlisted),
            kept: within(&kept),
            unread: unread.failed(),
        }
    }
}

impl Record {
    const SEARCH: [&'static str; 3] = [
        include_str!("../hook/answers.rs"),
        include_str!("../hook/answers/boundary.rs"),
        include_str!("../../../../../../claude-ports/src/lib.rs"),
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
            shortlisted: sum(|each| each.shortlisted),
            kept: sum(|each| each.kept),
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
