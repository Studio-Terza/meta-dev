use std::collections::BTreeMap;
use std::future::{Ready, ready};

use console_ports::Shown;
use design_ports::{Agent, AgentLoad, AgentUnload, Unlisted};
use dispatch_ports::Ran;
use file_ports::{Location, Text};
use id_ports::{Uid, UserId};
use json_derive::Ours;
use json_ports::{Fields, Json};
use machine::{Make, Read, State, Write};
use machine_derive::Asking;
use newtype::Enumerated;
use timer_ports::{Seconds, Timeout};

use super::super::Ground;
use crate::cli::failure::Failure;
use crate::cli::request::{Origin, Origins};
use crate::hook_event::HookEvent;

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
    settings: Write,
    #[asks]
    agents: Make,
    #[asks]
    jobs: Vec<Write>,
    launched: [Agent; 3],
    retired: AgentUnload,
}

#[derive(Asking, Debug)]
pub struct Reading<'ground> {
    #[asks]
    origin: Origins,
    #[asks]
    settings: Read,
    ground: &'ground Ground,
    harness: Location,
}

#[derive(Asking, Debug)]
pub struct Installing<'ground> {
    #[asks]
    user: Option<UserId>,
    harness: Option<Location>,
    ground: &'ground Ground,
}

impl<'ground> Installing<'ground> {
    pub fn new(ground: &'ground Ground, harness: Option<Location>) -> Installing<'ground> {
        Installing { user: harness.is_none().then(|| ground.user()), harness, ground }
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
    type Failure = Failure;
    type Next = Loading;

    fn next(self, _written: Self::Answer) -> Result<Loading, Failure> {
        let Saving { launched, retired, .. } = self;
        Ok(Loading {
            stopped: launched.iter().map(Agent::unloaded).collect(),
            started: launched.iter().map(Agent::loaded).collect(),
            retired,
        })
    }
}

impl State for Loading {
    type Failure = Failure;
    type Next = Ready<Shown>;

    fn next(self, LoadingAsks { started, .. }: Self::Answer) -> Result<Ready<Shown>, Failure> {
        let loaded = started.iter().all(|ran| matches!(ran, Ran::Succeeded(_)));
        loaded.then(|| ready(Shown::default())).ok_or(Failure::Unlaunched)
    }
}

impl Saving {
    fn rendered(ground: &Ground, harness: Location, origin: &Origin, fields: Fields) -> Result<Saving, Failure> {
        let listed = Settings::listed(HookEvent::VARIANTS, &harness, fields.without(Settings::HOOKS));
        let written = Json::Pretty.written(&listed).map_err(Failure::Render)?;
        let launched = ground.agents(origin, harness)?;
        let jobs = launched.iter().map(Agent::written).collect::<Result<Vec<Write>, Unlisted>>();
        Ok(Saving {
            settings: ground.settled(Text::new(format!("{written}\n"))),
            agents: ground.launching(),
            jobs: jobs.map_err(Failure::Unlisted)?,
            launched,
            retired: ground.retired(),
        })
    }
}

impl State for Reading<'_> {
    type Failure = Failure;
    type Next = Saving;

    fn next(self, ReadingAsks { origin, settings }: Self::Answer) -> Result<Saving, Failure> {
        let fields = settings.decoded::<Json, Fields>().map_err(Failure::Unsettled)?;
        Saving::rendered(self.ground, self.harness, &origin, fields)
    }
}

impl<'ground> State for Installing<'ground> {
    type Failure = Failure;
    type Next = Reading<'ground>;

    fn next(self, user: Self::Answer) -> Result<Reading<'ground>, Failure> {
        let Installing { harness, ground, .. } = self;
        let temporary = |named: Uid| Location::from(Settings::TEMPORARY).join(format!("{}{named}", Settings::HARNESS));
        let folder = harness.or_else(|| user.into_iter().flatten().next().map(temporary));
        Ok(Reading {
            origin: ground.origins(),
            settings: ground.settings(),
            ground,
            harness: folder.ok_or(Failure::Unidentified)?,
        })
    }
}
