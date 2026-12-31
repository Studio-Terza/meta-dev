use claude_ports::{Model, Prompt, Unreplied};
use console_ports::Shown;
use digest_ports::Digested;
use dispatch_ports::Unanswered;
use file_ports::{Bytes, Location, Size, Text};
use invariants::Ignoring;
use json_derive::Ours;
use json_ports::Json;
use machine::{Answerer, Driven, Ended, Fanned, Fetch, Played, Read, State, Step, Tape};
use machine_derive::Asking;
use pipeline::{Count, Measure};
use toml_ports::Toml;
use transcript_ports::{Instant, SessionId, Stop, Uuid};

use crate::failure::Failure;
use crate::ignored::Ignored;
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

pipeline::measured! {
    #[derive(Ours, Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
    struct Scored {
        cases: Count,
        injected: Count,
        bearing: Count,
        gold: Count,
        kept: Count,
        unread: Count,
    }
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
    scratch: Location,
}

#[derive(Asking, Debug)]
struct Searching {
    #[asks]
    asked: Fanned<Prompt<NodeId>>,
    stops: Vec<Stop>,
    history: Vec<Said>,
    tree: Tree,
    scratch: Location,
}

#[derive(Asking, Debug)]
struct Quoting {
    #[asks]
    selecting: Fanned<Prompt<Picked>>,
    cases: Vec<Case>,
    history: Vec<Said>,
    scored: Scored,
    scratch: Location,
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

    #[must_use]
    pub fn answered<A: Answerer>(
        self,
        places: &Places,
        record: Location,
        tape: Tape<'_, A>,
    ) -> Played<Result<Shown, Failure>> {
        match self {
            Recall::Checked => Checking { record: Read::new(record) }.driven(tape),
            Recall::Measured => Recall::measured(places).driven(tape),
        }
    }

    fn measured(places: &Places) -> Step<Gathering, Result<Shown, Failure>> {
        match Recall::SESSION.parse::<SessionId>().and_then(|session| Ok((session, Recall::AFTER.parse()?))) {
            Ok((session, after)) => Step::Next(Gathering {
                log: places.transcript(&session),
                owners: Fetch::new(OwnerHistory),
                tree: Read::new(places.tree()),
                after,
                scratch: places.scratch(),
            }),
            Err(blank) => Step::Ended(Ended::new(Err(Failure::Unplaced(blank)))),
        }
    }

    fn held_out(log: &Text, after: &Instant) -> Vec<Stop> {
        let stops = transcript_ports::Read::complete(&Bytes::from(log), Size::new(0)).stops();
        let injected = stops.into_iter().filter_map(|stop| stop.fed_with(Recall::INJECTED));
        let placed = injected.filter(|stop| stop.later_than(after).is_some());
        placed.skip(Recall::OFFSET).step_by(Recall::EVERY).collect()
    }

    fn judging(stop: &Stop, quotes: &[Quote], scratch: &Location) -> Prompt<Uuid> {
        let lines = quotes.iter().filter_map(|quote| Json::Compact.written(quote).ignoring(Ignored::Unencoded));
        let excerpts = lines.map(|line| format!("{line}\n")).collect::<Vec<String>>().concat();
        let asked = format!("{}\n\n{}\n\n{excerpts}", Stopped::new(stop), Recall::JUDGING);
        Prompt::new(&asked, Model::Opus, scratch)
    }

    fn unread<Item>(replies: &[Result<Vec<Item>, Unanswered<Unreplied>>]) -> Scored {
        Scored { unread: Count::of(replies.iter().filter(|reply| reply.is_err())), ..Scored::default() }
    }
}

impl State for Checking {
    type Next = Ended<Result<Shown, Failure>>;

    fn next(self, read: Self::Answer) -> Ended<Result<Shown, Failure>> {
        let record =
            read.map_err(Failure::Unfiled).and_then(|text| text.decoded::<Toml, Record>().map_err(Failure::Unrecorded));
        Ended::new(record.and_then(|measured| measured.checked(Task::digest())))
    }
}

impl State for Gathering {
    type Next = Step<Searching, Result<Shown, Failure>>;

    fn next(self, GatheringAsks { log, owners, tree }: Self::Answer) -> Self::Next {
        let Gathering { after, scratch, .. } = self;
        let gathered = log.map_err(Failure::Refused).and_then(|text| Ok((text, owners?, Tree::read(tree)?)));
        match gathered {
            Ok((text, history, planted)) => {
                let stops = Recall::held_out(&text, &after);
                let asked = Fanned::new(stops.iter().map(|stop| planted.searching(stop, &scratch)).collect());
                Step::Next(Searching { asked, stops, history, tree: planted, scratch })
            }
            Err(failure) => Step::Ended(Ended::new(Err(failure))),
        }
    }
}

impl State for Searching {
    type Next = Quoting;

    fn next(self, searched: Self::Answer) -> Quoting {
        let Searching { stops, history, tree, scratch, .. } = self;
        let gold = Count::total(stops.iter().map(|stop| Messages::shown_in(stop, &history).count()));
        let begun = Scored { cases: Count::of(&stops), gold, ..Recall::unread(&searched) };
        let read = stops.into_iter().zip(searched).map(|(stop, reply)| {
            let picks = tree.picked(reply.ignoring(Ignored::Unreplied).unwrap_or_default());
            let before = Said::before(&stop, &history);
            let passages = Passages::new(picks.among(&before, &tree.since(&before)));
            Some((passages.selecting(&stop, &scratch)?, Case { stop, passages }))
        });
        let (selecting, cases) = read.flatten().unzip();
        Quoting { selecting: Fanned::new(selecting), cases, history, scored: begun, scratch }
    }
}

impl State for Quoting {
    type Next = Judging;

    fn next(self, selected: Self::Answer) -> Judging {
        let Quoting { cases, history, scored, scratch, .. } = self;
        let unread = Recall::unread(&selected);
        let quoted = cases.into_iter().zip(selected).map(|(Case { stop, passages }, reply)| {
            let quotes = passages.quoted(&reply.ignoring(Ignored::Unreplied).unwrap_or_default());
            let shown = Messages::quoted(&quotes);
            let kept = Messages::shown_in(&stop, &history).shared(&shown).count();
            quotes.first()?;
            Some((Recall::judging(&stop, &quotes, &scratch), (shown, kept)))
        });
        let (judging, held): (Vec<Prompt<Uuid>>, Vec<(Messages, Count)>) = quoted.flatten().unzip();
        let (shown, kept): (Vec<Messages>, Vec<Count>) = held.into_iter().unzip();
        let injected = Count::total(shown.iter().map(Messages::count));
        let found = Scored { injected, kept: Count::total(kept), ..unread };
        Judging { asked: Fanned::new(judging), shown, scored: scored.joined(found) }
    }
}

impl State for Judging {
    type Next = Ended<Result<Shown, Failure>>;

    fn next(self, judged: Self::Answer) -> Ended<Result<Shown, Failure>> {
        let Judging { shown, scored, .. } = self;
        let unread = Recall::unread(&judged);
        let bearing = shown.iter().zip(judged).map(|(injected, reply)| {
            let listed: Messages = reply.ignoring(Ignored::Unreplied).into_iter().flatten().collect();
            listed.shared(injected).count()
        });
        let judging = Scored { bearing: Count::total(bearing), ..unread };
        let record = Record { search: Task::digest(), scored: scored.joined(judging) };
        Ended::new(Toml::written(&record).map(Shown::said).map_err(Failure::Unwritten))
    }
}

impl Record {
    fn checked(self, current: Digested) -> Result<Shown, Failure> {
        match (self.search == current, self.scored.unread == Count::default()) {
            (true, true) => Ok(self.scored.shown()),
            (true, false) => Err(Failure::Unread(self.scored.unread)),
            (false, _) => Err(Failure::Stale { recorded: self.search, current }),
        }
    }
}

impl Scored {
    fn shown(self) -> Shown {
        let Scored { cases, injected, bearing, gold, kept, .. } = self;
        Shown::said(format_args!(
            "{bearing} of {injected} passages shown over {cases} stops bear on their stop, by a judge; {kept} of the \
             {gold} passages the old hook injected are among them, heuristic evidence only\n"
        ))
    }
}
