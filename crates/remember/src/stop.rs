use claude_ports::Prompt;
use console_ports::Shown;
use file_ports::{Location, Root, Text};
use invariants::Ignoring;
use json_derive::Foreign;
use json_ports::Switch;
use machine::{
    Answerer, Both, Commit, Driven, Ended, Fetch, List, Make, Played, Read, ReadFrom, Refusal, State, Step, Tail,
    Tailed, Tape, Write,
};
use machine_derive::Asking;
use timer_ports::{Due, Timeout};
use transcript_ports::{Body, Reach, ReadTo, SessionCursors, SessionId, SessionRecords};

use crate::failure::Failure;
use crate::ignored::Ignored;
use crate::index::Index;
use crate::places::Places;
use crate::quoting::{Passages, Picked};
use crate::said::{OwnerHistory, Said};
use crate::tree::{NodeId, Picks, Ruling, Tree};

#[derive(Foreign, Debug, serde::Deserialize)]
pub struct Stopping {
    stop_hook_active: Switch,
    last_assistant_message: Option<Body>,
    session_id: SessionId,
    background_tasks: Vec<Running>,
    session_crons: Vec<Scheduled>,
}

#[derive(Debug, serde::Deserialize)]
struct Running {
    id: Location,
    description: Body,
}

#[derive(Debug, serde::Deserialize)]
struct Scheduled {}

#[derive(Debug)]
struct Turn {
    said: Option<Body>,
    lines: Vec<Shown>,
    places: Places,
}

#[derive(Asking, Debug)]
struct Listing {
    #[asks]
    cursors: Fetch<SessionCursors>,
    #[asks]
    transcripts: List,
    #[asks]
    outputs: Vec<Tail>,
    #[asks]
    stalled: Option<Read>,
    running: Vec<Running>,
    said: Option<Body>,
    places: Places,
}

#[derive(Asking, Debug)]
struct Reading {
    #[asks]
    reads: Vec<ReadFrom>,
    cursors: Vec<ReadTo>,
    turn: Turn,
}

#[derive(Asking, Debug)]
struct Storing {
    #[asks]
    commits: Vec<Commit>,
    turn: Turn,
}

#[derive(Asking, Debug)]
struct Gathering {
    #[asks]
    made: Vec<Make>,
    #[asks]
    owners: Fetch<OwnerHistory>,
    #[asks]
    tree: Read,
    #[asks]
    memories: List,
    said: Body,
    lines: Vec<Shown>,
    places: Places,
}

#[derive(Asking, Debug)]
struct Searching {
    #[asks]
    asked: Both<Prompt<NodeId>, Prompt<Ruling>>,
    #[asks]
    memories: Vec<Read>,
    index: Index,
    tree: Tree,
    history: Vec<Said>,
    fresh: Vec<Said>,
    said: Body,
    lines: Vec<Shown>,
    places: Places,
}

#[derive(Asking, Debug)]
struct Quoting {
    #[asks]
    kept: Vec<Write>,
    #[asks]
    selecting: Option<Prompt<Picked>>,
    passages: Passages,
    picks: Picks,
    lines: Vec<Shown>,
}

impl Stopping {
    const QUIET: u32 = 20 * 60;
    const STALLED: &'static str =
        "Nothing is running: no background shell or agent will wake you, so the turn has stalled.";
    const OVERRUN: &'static str =
        "OVERRUN: this background task has written nothing for 20 minutes; check it and stop it:";

    #[must_use]
    pub fn answered<A: Answerer>(self, places: Places, tape: Tape<'_, A>) -> Played<Result<Option<Shown>, Failure>> {
        self.listing(places).driven(tape)
    }

    fn listing(self, places: Places) -> Listing {
        let Stopping { stop_hook_active, last_assistant_message, session_id, background_tasks, session_crons } = self;
        let (cursors, transcripts) = (Fetch::new(SessionCursors), places.listing());
        match stop_hook_active {
            Switch::On => Listing {
                cursors,
                transcripts,
                outputs: Vec::new(),
                stalled: None,
                running: Vec::new(),
                said: None,
                places,
            },
            Switch::Off => Listing {
                cursors,
                transcripts,
                outputs: background_tasks
                    .iter()
                    .filter_map(|task| places.output(&session_id, &task.id, Timeout::from(Stopping::QUIET)))
                    .collect(),
                stalled: (background_tasks.is_empty() && session_crons.is_empty()).then(|| places.local()),
                running: background_tasks,
                said: last_assistant_message,
                places,
            },
        }
    }

    fn stalled(places: &Places, local: Result<Text, Refusal>) -> Shown {
        let queue = local.ignoring(Ignored::Unconfigured).and_then(|text| places.queue(&text));
        let named = queue.map_or_default(|file| format!(" What is open is in {}.", file.display()));
        Shown::said(format_args!("{}{named}", Stopping::STALLED))
    }
}

impl Running {
    fn overran(&self, output: Result<Tailed, Refusal>) -> Option<Shown> {
        let quiet = output.ignoring(Ignored::Unwritten)?.due(Timeout::from(Stopping::QUIET));
        (quiet == Due::Passed)
            .then(|| Shown::said(format_args!("{} {} ({})", Stopping::OVERRUN, self.id.display(), self.description)))
    }
}

impl Turn {
    fn told(lines: impl IntoIterator<Item = Shown>) -> Option<Shown> {
        let text: Vec<String> = lines.into_iter().map(|line| line.to_string()).collect();
        text.first().map(|_first| Shown::said(text.join("\n")))
    }
}

impl State for Listing {
    type Next = Step<Reading, Result<Option<Shown>, Failure>>;

    fn next(self, ListingAsks { cursors, transcripts, outputs, stalled }: Self::Answer) -> Self::Next {
        let Listing { running, said, places, .. } = self;
        let overran = running.iter().zip(outputs).filter_map(|(task, output)| task.overran(output));
        let lines = stalled.map(|local| Stopping::stalled(&places, local)).into_iter().chain(overran).collect();
        match cursors.and_then(|known| Ok((known, transcripts?))) {
            Ok((known, files)) => {
                let resumed = files.into_iter().filter_map(|file| {
                    let from = ReadTo::from(SessionId::transcript(&file)?).resumed(&known);
                    Some((from.reading(file), from))
                });
                let (reads, reached) = resumed.unzip();
                Step::Next(Reading { reads, cursors: reached, turn: Turn { said, lines, places } })
            }
            Err(refused) => Step::Ended(Ended::new(Err(Failure::Refused(refused)))),
        }
    }
}

impl State for Reading {
    type Next = Step<Storing, Result<Option<Shown>, Failure>>;

    fn next(self, read: Self::Answer) -> Self::Next {
        let Reading { cursors, turn, .. } = self;
        let grown = cursors.into_iter().zip(read).filter_map(|(from, bytes)| {
            let complete = bytes.map(|text| from.complete(&text));
            let records = |lines: transcript_ports::Read| {
                let to = lines.reached(&from)?;
                Some(Commit::of(SessionRecords::new(lines, to, Reach::Workspace)))
            };
            complete.map(records).transpose()
        });
        match grown.collect::<Result<Vec<Commit>, Refusal>>() {
            Ok(stored) => Step::Next(Storing { commits: stored, turn }),
            Err(refused) => Step::Ended(Ended::new(Err(Failure::Refused(refused)))),
        }
    }
}

impl State for Storing {
    type Next = Step<Gathering, Result<Option<Shown>, Failure>>;

    fn next(self, committed: Self::Answer) -> Self::Next {
        let Turn { said, lines, places } = self.turn;
        let stored = committed.into_iter().collect::<Result<Vec<_>, Refusal>>();
        match (stored, said) {
            (Err(refused), _) => Step::Ended(Ended::new(Err(Failure::Refused(refused)))),
            (Ok(_stored), None) => Step::Ended(Ended::new(Ok(Turn::told(lines)))),
            (Ok(_stored), Some(last)) => Step::Next(Gathering {
                made: places.made(),
                owners: Fetch::new(OwnerHistory),
                tree: Read::new(places.tree()),
                memories: List::new(Root::from(places.memory())),
                said: last,
                lines,
                places,
            }),
        }
    }
}

impl State for Gathering {
    type Next = Step<Searching, Result<Option<Shown>, Failure>>;

    fn next(self, GatheringAsks { made, owners, tree, memories }: Self::Answer) -> Self::Next {
        let Gathering { said, lines, places, .. } = self;
        let gathered = made.into_iter().collect::<Result<Vec<_>, Refusal>>().map_err(Failure::Refused);
        match gathered.and_then(|_made| Ok((owners?, Tree::read(tree)?, memories?))) {
            Ok((history, planted, files)) => {
                let scratch = places.scratch();
                let fresh = planted.since(&history);
                let filing = fresh.first().map(|_first| planted.attaching(&fresh, &scratch));
                let index = Index::new(Root::from(places.memory()), &files);
                Step::Next(Searching {
                    asked: Both::new(planted.searching(&said, &scratch), filing),
                    memories: index.reads(),
                    index,
                    tree: planted,
                    history,
                    fresh,
                    said,
                    lines,
                    places,
                })
            }
            Err(failure) => Step::Ended(Ended::new(Err(failure))),
        }
    }
}

impl State for Searching {
    type Next = Quoting;

    fn next(self, SearchingAsks { asked, memories }: Self::Answer) -> Quoting {
        let Searching { index, tree, history, fresh, said, lines, places, .. } = self;
        asked.heard(|searched, filed| {
            let picks = tree.picked(searched.ignoring(Ignored::Unreplied).unwrap_or_default());
            let passages = Passages::new(picks.among(&history, &fresh));
            let listed = filed.and_then(|reply| reply.ignoring(Ignored::Unreplied));
            let kept = listed.and_then(|rulings| {
                let grown = tree.grown(rulings, &fresh);
                let written = grown.written().ignoring(Ignored::Unencoded)?;
                Some(vec![Write::new(places.tree(), written), index.written(&grown, &history, memories)])
            });
            Quoting {
                kept: kept.unwrap_or_default(),
                selecting: passages.selecting(&said, &places.scratch()),
                passages,
                picks,
                lines,
            }
        })
    }
}

impl State for Quoting {
    type Next = Ended<Result<Option<Shown>, Failure>>;

    fn next(self, QuotingAsks { kept, selecting }: Self::Answer) -> Ended<Result<Option<Shown>, Failure>> {
        let Quoting { passages, picks, lines, .. } = self;
        let _kept: Vec<_> = kept.into_iter().filter_map(|written| written.ignoring(Ignored::Ungrafted)).collect();
        let picked = selecting.and_then(|reply| reply.ignoring(Ignored::Unreplied)).unwrap_or_default();
        let shown = picks.shown(&passages.quoted(&picked));
        Ended::new(Ok(Turn::told(lines.into_iter().chain(shown))))
    }
}
