use std::future::{Ready, ready};

use claude_ports::{Model, Prompt};
use console_ports::Shown;
use digest_ports::Digested;
use file_ports::{Bytes, Size, Text};
use json_derive::Ours;
use json_ports::{Json, JsonFailure};
use machine::{Answerer, Driven, Fanned, Fetch, Read, State};
use machine_derive::Asking;
use pipeline::{Count, Measure};
use toml_ports::Toml;
use transcript_ports::{Instant, SessionId, Stop, Uuid};

use crate::failure::Failure;
use crate::places::Places;
use crate::quoting::{Passages, Picked};
use crate::said::{Messages, OwnerHistory, Quote, Said};
use crate::task::{Stopped, Task};
use crate::tree::{NodeId, Tree};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recall {
    Measured,
    Checked,
}

#[derive(Ours, Clone, Copy, Debug, Default, serde::Serialize, serde::Deserialize)]
struct Scored {
    cases: Count,
    injected: Count,
    bearing: Count,
    gold: Count,
    kept: Count,
}

#[derive(Ours, Debug, serde::Serialize, serde::Deserialize)]
struct Record {
    search: Digested,
    scored: Scored,
}

#[derive(Debug)]
struct Case {
    stop: Stop,
    passages: Passages,
}

#[derive(Asking, Debug)]
struct Checking {
    #[asks]
    record: Read,
}

#[derive(Asking, Debug)]
struct Gathering {
    #[asks]
    log: Read,
    #[asks]
    owners: Fetch<OwnerHistory>,
    #[asks]
    tree: Read,
    after: Instant,
    places: Places,
}

#[derive(Asking, Debug)]
struct Searching {
    #[asks]
    asked: Fanned<Prompt<NodeId>>,
    stops: Vec<Stop>,
    history: Vec<Said>,
    tree: Tree,
    places: Places,
}

#[derive(Asking, Debug)]
struct Quoting {
    #[asks]
    selecting: Fanned<Prompt<Picked>>,
    cases: Vec<Case>,
    history: Vec<Said>,
    scored: Scored,
    places: Places,
}

#[derive(Asking, Debug)]
struct Judging {
    #[asks]
    asked: Fanned<Prompt<Uuid>>,
    shown: Vec<Messages>,
    scored: Scored,
}

impl Recall {
    const SESSION: &'static str = "800f3fae-9070-4428-8bf1-c7b62215cee6";
    const AFTER: &'static str = "2026-11-28T08:27:00Z";
    const INJECTED: &'static str = "Earlier owner words bearing on this:\n";
    const EVERY: usize = 20;
    const OFFSET: usize = 1;
    const JUDGING: &'static str = "Below, as JSON lines, are excerpts of the owner's earlier messages that a search \
                                   showed the agent beside its message.\nJudge each excerpt on its own: does it \
                                   bear on the message, as an earlier answer to anything it asks, a decision, rule, \
                                   preference or instruction it should follow, or the next step the owner set?\nList \
                                   the uuids of the excerpts that bear on it.";

    pub fn answered(self, places: Places, record: Read, answers: &impl Answerer) -> Result<Shown, Failure> {
        match self {
            Recall::Checked => Checking { record }.driven(answers),
            Recall::Measured => {
                let session = Recall::SESSION.parse::<SessionId>()?;
                let gathering = Gathering {
                    log: places.transcript(&session),
                    owners: Fetch::new(OwnerHistory),
                    tree: places.tree(),
                    after: Recall::AFTER.parse()?,
                    places,
                };
                gathering.driven(answers)
            }
        }
    }

    fn held_out(log: &Text, after: &Instant) -> Result<Vec<Stop>, JsonFailure> {
        let stops = transcript_ports::Read::complete(&Bytes::from(log), Size::new(0))?.stops();
        let injected = stops.into_iter().filter_map(|stop| stop.fed_with(Recall::INJECTED));
        let placed = injected.filter(|stop| stop.later_than(after).is_some());
        Ok(placed.skip(Recall::OFFSET).step_by(Recall::EVERY).collect())
    }

    fn judging(stop: &Stop, quotes: &[Quote], places: &Places) -> Result<Prompt<Uuid>, JsonFailure> {
        let lines = quotes.iter().map(|quote| Ok(format!("{}\n", Json::Compact.written(quote)?)));
        let excerpts = lines.collect::<Result<String, JsonFailure>>()?;
        let asked = format!("{}\n\n{}\n\n{excerpts}", Stopped::new(stop), Recall::JUDGING);
        Ok(places.asking(&asked, Model::Opus))
    }
}

impl State for Checking {
    type Failure = Failure;
    type Next = Ready<Shown>;

    fn next(self, read: Self::Answer) -> Result<Ready<Shown>, Failure> {
        let record = read.decoded::<Toml, Record>().map_err(Failure::Unrecorded)?;
        record.checked(Task::digest()).map(ready)
    }
}

impl State for Gathering {
    type Failure = Failure;
    type Next = Searching;

    fn next(self, GatheringAsks { log, owners: history, tree }: Self::Answer) -> Result<Searching, Failure> {
        let Gathering { after, places, .. } = self;
        let planted = Tree::read(&tree)?;
        let stops = Recall::held_out(&log, &after)?;
        let asked = stops.iter().map(|stop| planted.searching(stop, &places)).collect::<Result<_, _>>()?;
        Ok(Searching { asked: Fanned::new(asked), stops, history, tree: planted, places })
    }
}

impl State for Searching {
    type Failure = Failure;
    type Next = Quoting;

    fn next(self, searched: Self::Answer) -> Result<Quoting, Failure> {
        let Searching { stops, history, tree, places, .. } = self;
        let gold = Count::total(stops.iter().map(|stop| Messages::shown_in(stop, &history).count()));
        let scored = Scored { cases: Count::of(&stops), gold, ..Scored::default() };
        let read = stops.into_iter().zip(searched).filter_map(|(stop, reply)| {
            let before = Said::before(&stop, &history);
            let passages = Passages::new(tree.picked(reply).among(&before, &tree.since(&before)));
            let asked = passages.selecting(&stop, &places).transpose()?;
            Some(asked.map(|selecting| (selecting, Case { stop, passages })))
        });
        let (selecting, cases) = read.collect::<Result<Vec<_>, _>>()?.into_iter().unzip();
        Ok(Quoting { selecting: Fanned::new(selecting), cases, history, scored, places })
    }
}

impl State for Quoting {
    type Failure = Failure;
    type Next = Judging;

    fn next(self, selected: Self::Answer) -> Result<Judging, Failure> {
        let Quoting { cases, history, scored, places, .. } = self;
        let quoted = cases.into_iter().zip(selected).filter_map(|(Case { stop, passages }, reply)| {
            let quotes = passages.quoted(&reply);
            let shown = Messages::quoted(&quotes);
            let kept = Messages::shown_in(&stop, &history).shared(&shown).count();
            quotes.first()?;
            Some(Recall::judging(&stop, &quotes, &places).map(|judging| (judging, (shown, kept))))
        });
        let asked = quoted.collect::<Result<Vec<_>, _>>()?;
        let (judging, held): (Vec<Prompt<Uuid>>, Vec<(Messages, Count)>) = asked.into_iter().unzip();
        let (shown, kept): (Vec<Messages>, Vec<Count>) = held.into_iter().unzip();
        let injected = Count::total(shown.iter().map(Messages::count));
        Ok(Judging {
            asked: Fanned::new(judging),
            shown,
            scored: Scored { injected, kept: Count::total(kept), ..scored },
        })
    }
}

impl State for Judging {
    type Failure = Failure;
    type Next = Ready<Shown>;

    fn next(self, judged: Self::Answer) -> Result<Ready<Shown>, Failure> {
        let Judging { shown, scored, .. } = self;
        let bearing = shown.iter().zip(judged).map(|(injected, reply)| {
            let listed: Messages = reply.into_iter().collect();
            listed.shared(injected).count()
        });
        let record = Record { search: Task::digest(), scored: Scored { bearing: Count::total(bearing), ..scored } };
        Toml::written(&record).map(|written| ready(Shown::said(written))).map_err(Failure::Unwritten)
    }
}

impl Record {
    fn checked(self, current: Digested) -> Result<Shown, Failure> {
        if self.search == current {
            Ok(self.scored.shown())
        } else {
            Err(Failure::Stale { recorded: self.search, current })
        }
    }
}

impl Scored {
    fn shown(self) -> Shown {
        let Scored { cases, injected, bearing, gold, kept } = self;
        Shown::said(format_args!(
            "{bearing} of {injected} passages shown over {cases} stops bear on their stop, by a judge; {kept} of the \
             {gold} passages the old hook injected are among them, heuristic evidence only\n"
        ))
    }
}
