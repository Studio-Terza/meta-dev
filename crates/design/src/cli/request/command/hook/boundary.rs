use std::collections::BTreeMap;

use console_ports::Shown;
use design_ports::{Agent, AgentLoad, AgentUnload, Unlisted};
use dispatch_ports::Ran;
use file_ports::{Location, Text};
use id_ports::UserId;
use invariants::Ignoring;
use json_derive::Ours;
use json_ports::{Fields, Json};
use machine::{Edge, Ended, Make, Read, Refusal, State, Write, Written};
use machine_derive::{Asking, Next};
use newtype::Enumerated;
use timer_ports::{Seconds, Timeout};

use super::super::Ground;
use crate::cli::failure::Failure;
use crate::cli::request::ignored::Ignored;
use crate::cli::request::{Kept, Local, Locals};
use crate::cli::uttered::Uttered;
use crate::{HookEvent, Outcome};

#[derive(Debug)]
pub struct Installing;

#[derive(Debug, serde::Serialize, Ours)]
struct Settings {
    hooks: BTreeMap<HookEvent, [Matcher; 1]>,
    #[serde(flatten)]
    rest: Fields,
}

#[derive(Debug, serde::Serialize, Ours)]
struct Matcher {
    #[serde(skip_serializing_if = "Option::is_none")]
    matcher: Option<Tool>,
    hooks: [Handler; 1],
}

#[derive(serde::Serialize, Ours, Clone, Copy, Debug, PartialEq, Eq)]
enum Tool {
    Bash,
    #[serde(rename = "Edit|MultiEdit|Write")]
    Edits,
}

#[derive(Debug, serde::Serialize, Ours)]
struct Handler {
    #[serde(rename = "type")]
    kind: Handling,
    command: Shown,
    timeout: Seconds,
}

#[derive(Clone, Copy, Debug, serde::Serialize, Ours)]
#[serde(rename_all = "lowercase")]
enum Handling {
    Command,
}

#[derive(Next, Debug)]
pub enum Identified<'ground> {
    Identifying(Identifying<'ground>),
    Reading(Reading<'ground>),
    Ended(Ended<Result<Uttered, Failure>>),
}

#[derive(Next, Debug)]
pub enum Rendered {
    Saving(Saving),
    Ended(Ended<Result<Uttered, Failure>>),
}

#[derive(Next, Debug)]
pub enum Saved {
    Loading(Loading),
    Ended(Ended<Result<Uttered, Failure>>),
}

#[derive(Asking, Debug)]
pub struct Loading {
    #[asks]
    stopped: Vec<AgentUnload>,
    #[asks]
    started: Vec<AgentLoad>,
    #[asks]
    retired: AgentUnload,
}

#[derive(Asking, Debug)]
pub struct Saving {
    #[asks]
    folder: Option<Make>,
    #[asks]
    settings: Write,
    #[asks]
    agents: Make,
    #[asks]
    jobs: Vec<Write>,
    loading: Loading,
}

#[derive(Asking, Debug)]
pub struct Reading<'ground> {
    #[asks]
    local: Locals,
    #[asks]
    read: Read,
    ground: &'ground Ground,
    harness: Location,
}

#[derive(Asking, Debug)]
pub struct Identifying<'ground> {
    #[asks]
    user: UserId,
    ground: &'ground Ground,
}

impl<'ground> Edge<&'ground Ground> for Installing {
    type Next = Identified<'ground>;

    fn take(self, ground: &'ground Ground) -> Identified<'ground> {
        match ground.harnessed() {
            Some(harness) => Identified::Reading(Reading::new(ground, harness)),
            None => Identified::Identifying(Identifying { user: ground.user(), ground }),
        }
    }
}

impl<'ground> Reading<'ground> {
    fn new(ground: &'ground Ground, harness: Location) -> Reading<'ground> {
        Reading { local: ground.locals(), read: Read::new(ground.kept(Kept::Settings)), ground, harness }
    }

    fn configured(read: Result<Text, Refusal>) -> Result<Fields, Failure> {
        match read {
            Ok(text) => text.decoded::<Json, Fields>().map_err(Failure::Unsettled),
            Err(Refusal::Missing) => Ok(Fields::default()),
            Err(refused) => Err(Failure::Unsaved(refused)),
        }
    }
}

impl Settings {
    const HOOKS: &'static str = "hooks";
    const TEMPORARY: &'static str = "/private/tmp";
    const HARNESS: &'static str = "claude-";

    fn listed(events: &[HookEvent], harness: &Location, rest: Fields) -> Settings {
        Settings {
            rest,
            hooks: events
                .iter()
                .map(|event| {
                    let command = Shown::said(format_args!(
                        "design --workspace \"$CLAUDE_PROJECT_DIR\" --harness \"{}\" hook {event}",
                        harness.display()
                    ));
                    let matcher = match event {
                        HookEvent::Stop => Matcher::running(None, command, 3600),
                        HookEvent::PreToolUse => Matcher::running(Some(Tool::Bash), command, 30),
                        HookEvent::PostToolUse => Matcher::running(Some(Tool::Edits), command, 30),
                    };
                    (*event, [matcher])
                })
                .collect(),
        }
    }
}

impl Matcher {
    fn running(matcher: Option<Tool>, command: Shown, within: impl Into<Timeout>) -> Matcher {
        let timeout = Seconds::from(within.into());
        Matcher { matcher, hooks: [Handler { kind: Handling::Command, command, timeout }] }
    }
}

impl State for Saving {
    type Next = Saved;

    fn next(self, SavingAsks { folder: made, settings: wrote, agents: folded, jobs: listed }: Self::Answer) -> Saved {
        let answered = made.into_iter().chain([wrote, folded]).chain(listed);
        match answered.collect::<Result<Vec<Written>, Refusal>>() {
            Ok(_written) => Saved::Loading(self.loading),
            Err(refused) => Saved::Ended(Ended::new(Err(Failure::Unsaved(refused)))),
        }
    }
}

impl State for Loading {
    type Next = Ended<Result<Uttered, Failure>>;

    fn next(self, LoadingAsks { started, .. }: Self::Answer) -> Ended<Result<Uttered, Failure>> {
        let loaded = started.iter().all(|ran| matches!(ran, Some(Ran::Succeeded(_))));
        Ended::new(loaded.then(|| Uttered::silent(Ok(Outcome::Settings))).ok_or(Failure::Unlaunched))
    }
}

impl Saving {
    fn rendered(ground: &Ground, harness: &Location, local: &Local, fields: Fields) -> Result<Saving, Failure> {
        let listed = Settings::listed(HookEvent::VARIANTS, harness, fields.without(Settings::HOOKS));
        let written = Json::Pretty.written(&listed).map_err(Failure::Render)?;
        let file = ground.kept(Kept::Settings);
        let origin = local.origin().ok_or(Failure::Uncheckedout)?;
        let (agents, folder) = (ground.agents(&origin, harness)?, ground.launched());
        let place = |agent: &Agent| (agent.file(&folder), folder.clone());
        let jobs = agents.iter().map(|agent| Ok(Write::new(agent.file(&folder), agent.listed()?)));
        Ok(Saving {
            folder: file.parent().map(Make::new),
            settings: Write::new(file, Text::new(format!("{written}\n"))),
            agents: Make::new(folder.clone()),
            jobs: jobs.collect::<Result<Vec<Write>, Unlisted>>().map_err(Failure::Unlisted)?,
            loading: Loading {
                stopped: agents.iter().map(place).map(|(job, at)| AgentUnload::new(job, at)).collect(),
                started: agents.iter().map(place).map(|(job, at)| AgentLoad::new(job, at)).collect(),
                retired: AgentUnload::new(Agent::retired(&folder), folder),
            },
        })
    }
}

impl State for Reading<'_> {
    type Next = Rendered;

    fn next(self, ReadingAsks { local, read }: Self::Answer) -> Rendered {
        let Reading { ground, harness, .. } = self;
        match Reading::configured(read).and_then(|fields| Saving::rendered(ground, &harness, &local, fields)) {
            Ok(saving) => Rendered::Saving(saving),
            Err(failure) => Rendered::Ended(Ended::new(Err(failure))),
        }
    }
}

impl<'ground> State for Identifying<'ground> {
    type Next = Identified<'ground>;

    fn next(self, answered: Self::Answer) -> Identified<'ground> {
        let Identifying { ground, .. } = self;
        let user = answered.ignoring(Ignored::Unidentified).and_then(|printed| printed.into_iter().next());
        let harness = user
            .ok_or(Failure::Unidentified)
            .map(|named| Location::from(Settings::TEMPORARY).join(format!("{}{named}", Settings::HARNESS)));
        match harness {
            Ok(path) => Identified::Reading(Reading::new(ground, path)),
            Err(failure) => Identified::Ended(Ended::new(Err(failure))),
        }
    }
}
