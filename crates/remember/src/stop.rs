use std::fmt;
use std::future::{Ready, ready};

use claude_ports::Prompt;
use console_ports::Shown;
use file_ports::{Location, Naming};
use json_derive::Foreign;
use json_ports::Switch;
use machine::{
    Answerer, Both, Commit, Driven, Fetch, FileOf, Idle, List, Make, Read, ReadFrom, Refusal, State, Step, Write,
};
use machine_derive::Asking;
use timer_ports::{Elapsed, Timeout};
use transcript_ports::{Body, ReadTo, SessionCursors, SessionId, SessionRecords};

use crate::failure::Failure;
use crate::index::{Front, Index};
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
enum Warning {
    Stalled,
    Overran(Running),
}

#[derive(Debug)]
struct Turn {
    said: Option<Body>,
    lines: Vec<Warning>,
    places: Places,
}

#[derive(Asking, Debug)]
struct Listing {
    #[asks]
    cursors: Fetch<SessionCursors>,
    #[asks]
    transcripts: List<transcript_ports::Read>,
    #[asks]
    outputs: Vec<Idle>,
    stalled: Option<Warning>,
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
    memories: List<Front>,
    said: Body,
    lines: Vec<Warning>,
    places: Places,
}

#[derive(Asking, Debug)]
struct Searching {
    #[asks]
    asked: Both<Prompt<NodeId>, Prompt<Ruling>>,
    #[asks]
    memories: Vec<FileOf<Front>>,
    tree: Tree,
    history: Vec<Said>,
    fresh: Vec<Said>,
    said: Body,
    lines: Vec<Warning>,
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
    lines: Vec<Warning>,
}

impl Stopping {
    const QUIET: u32 = 20 * 60;

    pub fn answered(self, places: Places, answers: &impl Answerer) -> Result<Option<Shown>, Failure> {
        self.listing(places).driven(answers)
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
                outputs: background_tasks.iter().filter_map(|task| places.output(&session_id, &task.id)).collect(),
                stalled: (background_tasks.is_empty() && session_crons.is_empty()).then_some(Warning::Stalled),
                running: background_tasks,
                said: last_assistant_message,
                places,
            },
        }
    }
}

impl Running {
    fn overran(self, quiet: Option<Elapsed>) -> Option<Warning> {
        (quiet? >= Elapsed::from(Timeout::from(Stopping::QUIET))).then_some(Warning::Overran(self))
    }
}

impl Warning {
    const STALLED: &'static str =
        "Nothing is running: no background shell or agent will wake you, so the turn has stalled.";
    const OVERRUN: &'static str =
        "OVERRUN: this background task has written nothing for 20 minutes; check it and stop it:";
}

impl fmt::Display for Warning {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Warning::Stalled => formatter.write_str(Warning::STALLED),
            Warning::Overran(Running { id, description }) => {
                write!(formatter, "{} {} ({description})", Warning::OVERRUN, id.display())
            }
        }
    }
}

impl Turn {
    fn told(lines: &[Warning], quoted: Option<Shown>) -> Option<Shown> {
        let text: Vec<String> =
            lines.iter().map(ToString::to_string).chain(quoted.map(|passage| passage.to_string())).collect();
        text.first().map(|_first| Shown::said(text.join("\n")))
    }
}

impl State for Listing {
    type Failure = Failure;
    type Next = Reading;

    fn next(self, ListingAsks { cursors: known, transcripts, outputs }: Self::Answer) -> Result<Reading, Failure> {
        let Listing { stalled, running, said, places, .. } = self;
        let overran = running.into_iter().zip(outputs).filter_map(|(task, output)| task.overran(output));
        let lines = stalled.into_iter().chain(overran).collect();
        let resumed = transcripts.into_iter().filter_map(|file| {
            let from = ReadTo::from(file.called::<SessionId>(Naming::Stem)?).resumed(&known);
            Some((from.reading(&file), from))
        });
        let (reads, cursors) = resumed.unzip();
        Ok(Reading { reads, cursors, turn: Turn { said, lines, places } })
    }
}

impl State for Reading {
    type Failure = Failure;
    type Next = Storing;

    fn next(self, read: Self::Answer) -> Result<Storing, Failure> {
        let Reading { cursors, turn, .. } = self;
        let grown = cursors.into_iter().zip(read).filter_map(|(from, bytes)| {
            let records = |lines: transcript_ports::Read| {
                let to = lines.reached(&from)?;
                Some(Commit::of(SessionRecords::new(lines, to)).map_err(Refusal::from))
            };
            from.complete(&bytes).map(records).transpose().map(Result::flatten)
        });
        Ok(Storing { commits: grown.collect::<Result<_, _>>()?, turn })
    }
}

impl State for Storing {
    type Failure = Failure;
    type Next = Step<Gathering, Option<Shown>>;

    fn next(self, _: Self::Answer) -> Result<Self::Next, Failure> {
        let Turn { said, lines, places } = self.turn;
        Ok(match said {
            None => Step::Ended(Turn::told(&lines, None)),
            Some(last) => Step::Next(Gathering {
                made: places.made(),
                owners: Fetch::new(OwnerHistory),
                tree: places.tree(),
                memories: places.memories(),
                said: last,
                lines,
                places,
            }),
        })
    }
}

impl State for Gathering {
    type Failure = Failure;
    type Next = Searching;

    fn next(self, GatheringAsks { owners: history, tree, memories, .. }: Self::Answer) -> Result<Searching, Failure> {
        let Gathering { said, lines, places, .. } = self;
        let planted = Tree::read(&tree)?;
        let fresh = planted.since(&history);
        let filing = fresh.first().map(|_first| planted.attaching(&fresh, &places)).transpose()?;
        Ok(Searching {
            asked: Both::new(planted.searching(&said, &places)?, filing),
            memories: Index::listing(memories),
            tree: planted,
            history,
            fresh,
            said,
            lines,
            places,
        })
    }
}

impl State for Searching {
    type Failure = Failure;
    type Next = Quoting;

    fn next(self, SearchingAsks { asked, memories: read }: Self::Answer) -> Result<Quoting, Failure> {
        let Searching { memories, tree, history, fresh, said, lines, places, .. } = self;
        asked.heard(|searched, filed| {
            let picks = tree.picked(searched);
            let passages = Passages::new(picks.among(&history, &fresh));
            let grown = filed.map(|rulings| tree.grown(rulings, &fresh));
            let kept = grown.map(|taller| {
                let index = Index::of(&memories, read).written(&taller, &history);
                Ok::<_, Failure>(vec![places.grown(taller.written()?), places.indexed(index)])
            });
            Ok(Quoting {
                kept: kept.transpose()?.unwrap_or_default(),
                selecting: passages.selecting(&said, &places)?,
                passages,
                picks,
                lines,
            })
        })
    }
}

impl State for Quoting {
    type Failure = Failure;
    type Next = Ready<Option<Shown>>;

    fn next(self, QuotingAsks { selecting, .. }: Self::Answer) -> Result<Ready<Option<Shown>>, Failure> {
        let Quoting { passages, picks, lines, .. } = self;
        Ok(ready(Turn::told(&lines, picks.shown(&passages.quoted(&selecting.unwrap_or_default())))))
    }
}
