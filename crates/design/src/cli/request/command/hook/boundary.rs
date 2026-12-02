mod harness;

use std::collections::BTreeMap;
use std::fmt;
use std::ops::Not;
use std::path::Path;

use console_ports::Shown;
use design_messages::{EndedTasks, LastSaid, Overran, Overruns, OwnerHistory, Said};
use dispatch_ports::Unanswered;
use file_ports::{Bytes, Files, Kind};
use gh_ports::Listed;
use grammar::lines::Lines;
use id_ports::{Uid, Unidentified, UserId};
use json_ports::{Fields, Json, Switch};
use newtype::{Enumerated, Newtype, Ours, Serialize, Wrapping};
use store_ports::Store;
use timer_ports::{Timeout, Wall};
use transcript_ports::{Body, SessionId, Uuid};

use super::super::Ground;
use super::super::crew::{Asked, Tape};
use super::super::ingest::Ingest;
use super::answers::{Answers, Moment};
use super::reply::{Hook, Reply};
use super::subagent::Hub;
use crate::cli::failure::Failure;
use crate::cli::request::ignored::Ignored;
use crate::cli::request::{Detail, Given, Kept, Line, Local, MessageRef, Named, Queue};
use crate::cli::uttered::Uttered;
use crate::{HookEvent, Outcome};
pub use harness::Stopped;
use harness::{Halt, Harness, Tasks};
use invariants::Ignoring;

#[derive(Debug, serde::Serialize, Ours)]
pub struct Settings {
    hooks: BTreeMap<HookEvent, Vec<Matcher>>,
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
    #[serde(rename = "Agent|SendMessage")]
    Briefs,
    #[serde(rename = "Edit|MultiEdit|Write")]
    Edits,
}

#[derive(Debug, serde::Serialize, Ours)]
struct Handler {
    #[serde(rename = "type")]
    kind: Handling,
    command: Command,
    timeout: Seconds,
}

#[derive(Clone, Copy, Debug, serde::Serialize, Ours)]
#[serde(rename_all = "lowercase")]
enum Handling {
    Command,
}

#[derive(Newtype, Serialize, Debug)]
struct Command(String);

#[derive(Newtype, Serialize, Clone, Copy, Debug)]
struct Seconds(u32);

#[derive(Debug, serde::Deserialize)]
pub struct Stopping {
    #[serde(rename = "stop_hook_active")]
    continuation: Continuation,
    #[serde(rename = "last_assistant_message", default)]
    said: Option<Body>,
    #[serde(rename = "session_id", default)]
    session: Option<SessionId>,
}

#[derive(Debug)]
pub struct Observed<'ground, 'run, F: Files, S: Store> {
    ground: &'ground Ground<'run, F, S>,
    tasks: Option<Tasks>,
}

#[derive(Debug)]
struct Queued<'shown, 'ground, 'run, F: Files, S: Store> {
    queue: &'shown Queue,
    landed: &'shown [Listed],
    naming: &'shown Naming<'ground, 'run, F, S>,
}

#[derive(Debug)]
struct Naming<'ground, 'run, F: Files, S: Store> {
    ground: &'ground Ground<'run, F, S>,
    specs: Option<&'ground Given>,
    owners: Vec<Said>,
}

#[derive(Debug)]
struct Stop {
    halt: Halt,
    fresh: Vec<Body>,
    answers: Option<Answers>,
    queue: Option<Drained>,
}

#[derive(Debug)]
enum Drained {
    Unread(Shown),
    Read { file: Given, queue: Box<Queue>, changed_from: Option<Queue>, shown: Option<Shown> },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Continuing;

#[derive(serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(from = "Switch")]
struct Continuation(Option<Continuing>);

impl Settings {
    const HOOKS: &'static str = "hooks";
    const TEMPORARY: &'static str = "/private/tmp";
    const HARNESS: &'static str = "claude-";
    const QUICK: Timeout = Timeout::new(60);

    pub fn installed<F: Files, S: Store>(ground: &Ground<'_, F, S>, tape: &Tape<'_>) -> Result<Uttered, Failure> {
        let harness = Settings::harness(ground, tape)?;
        let queued = ground.local().queue;
        let read = queued.as_ref().map(|queue| ground.queue(queue)).transpose()?;
        let file = ground.kept(Kept::Settings);
        let configured: Fields = match ground.kind(&file) {
            Kind::Missing => Fields::default(),
            Kind::File | Kind::Directory | Kind::Link => {
                let text = ground.files().read_text(file.inner()).map_err(Failure::Unsaved)?;
                Json::read(text.read()).map_err(Failure::Unsettled)?
            }
        };
        let settings = Settings::listed(HookEvent::VARIANTS, &harness, configured.without(Settings::HOOKS));
        let written = Json::Pretty.written(&settings).map_err(Failure::Render)?;
        file.parent().map(|directory| ground.prepared(&directory)).transpose()?;
        ground
            .files()
            .write(file.inner(), Bytes::new(format!("{written}\n").into_bytes()))
            .map_err(Failure::Unsaved)?;
        let cleared = queued.zip(read).and_then(|(queue, held)| {
            let installed = held.clone().installed();
            (installed != held).then_some((queue, installed))
        });
        cleared.map(|(queue, installed)| ground.queued(&queue, &installed)).transpose()?;
        Ok(Uttered::silent(Ok(Outcome::Settings)))
    }

    fn listed(events: &[HookEvent], harness: &Given, rest: Fields) -> Settings {
        Settings {
            rest,
            hooks: events
                .iter()
                .map(|event| {
                    let matchers = Settings::matchers(*event)
                        .iter()
                        .map(|matcher| Matcher {
                            matcher: *matcher,
                            hooks: [Settings::handler(*event, *matcher, harness)],
                        })
                        .collect();
                    (*event, matchers)
                })
                .collect(),
        }
    }

    fn harness<F: Files, S: Store>(ground: &Ground<'_, F, S>, tape: &Tape<'_>) -> Result<Given, Failure> {
        let identified = || {
            let answered: Result<Uid, Unanswered<Unidentified>> =
                tape.spoke(&UserId, ground.workspace(), Self::QUICK)?;
            let user = answered.ignoring(Ignored::Unidentified).ok_or(Failure::Unidentified)?;
            Ok(Given::new(Path::new(Self::TEMPORARY).join(format!("{}{user}", Self::HARNESS))))
        };
        ground.harness().map_or_else(identified, |configured| Ok(ground.rendered(configured)))
    }

    const fn matchers(event: HookEvent) -> &'static [Option<Tool>] {
        match event {
            HookEvent::Stop | HookEvent::SubagentStop => &[None],
            HookEvent::PreToolUse => &[Some(Tool::Bash), Some(Tool::Briefs)],
            HookEvent::PostToolUse => &[Some(Tool::Bash), Some(Tool::Edits)],
        }
    }

    fn handler(event: HookEvent, matcher: Option<Tool>, harness: &Given) -> Handler {
        Handler {
            kind: Handling::Command,
            command: Command(format!(
                "design --workspace \"$CLAUDE_PROJECT_DIR\" --harness \"{}\" hook {event}",
                harness.inner().display()
            )),
            timeout: Settings::seconds(event, matcher),
        }
    }

    const fn seconds(event: HookEvent, matcher: Option<Tool>) -> Seconds {
        Seconds(match event {
            HookEvent::Stop => 3600,
            HookEvent::SubagentStop => 1500,
            HookEvent::PreToolUse => match matcher {
                Some(Tool::Briefs) => 300,
                Some(Tool::Bash | Tool::Edits) | None => 30,
            },
            HookEvent::PostToolUse => match matcher {
                Some(Tool::Edits) => 30,
                Some(Tool::Bash | Tool::Briefs) | None => 1800,
            },
        })
    }
}

impl Hook for Stopping {
    fn answered<F: Files + Clone, S: Store>(
        &self,
        ground: &Ground<'_, F, S>,
        tape: &Tape<'_>,
    ) -> Result<Reply<'_>, Failure> {
        let store = ground.store();
        ground.prepared(tape.scratch())?;
        Ingest::read(store, &ground.transcripts())?;
        let stopped = Stopped::from(store.read(EndedTasks)?);
        let tasks = self.tasks(ground, tape.now()).map(|tasks| tasks.unstopped(&stopped));
        Ok(self.decided(tape, &Observed::new(ground, tasks))?)
    }
}

impl Stopping {
    const STALLED: &'static str =
        "Nothing is running: no background shell or agent will wake you, so the turn has stalled.";
    const OVERRUN: &'static str =
        "OVERRUN: these background tasks ran 20 minutes without finishing or writing output; check and stop them:";

    pub fn tasks<F: Files, S: Store>(&self, ground: &Ground<'_, F, S>, now: Wall) -> Option<Tasks> {
        let harness = Harness::new(ground.files(), ground.harness(), now);
        self.session.as_ref().map(|session| harness.tasks(&ground.transcript(session)))
    }

    fn decided<F: Files, S: Store>(
        &self,
        tape: &Tape<'_>,
        observed: &Observed<'_, '_, F, S>,
    ) -> Result<Reply<'static>, Asked> {
        let stopped = match self.continuation.0 {
            Some(Continuing) => Vec::new(),
            None => observed.acted(observed.measured(tape, self)?),
        };
        let passed = Reply::Pass(Outcome::Hooked(HookEvent::Stop));
        let joined = || stopped.iter().map(Shown::read).collect::<Vec<&str>>().join("\n");
        Ok(stopped.first().map_or(passed, |_first| Reply::Block { reason: Shown::said(joined()) }))
    }

    fn stored(&self, store: &impl Store) -> Option<Body> {
        let session = self.session.clone()?;
        store.read(LastSaid::from(session)).ignoring(Ignored::Unanswered).flatten()
    }

    fn lead(halt: Halt, fresh: &[Body]) -> Option<Shown> {
        match halt {
            Halt::Overrun => Some(Self::overran(fresh)),
            Halt::Stalled => Some(Shown::said(Self::STALLED)),
            Halt::Live => None,
        }
    }

    fn overran(fresh: &[Body]) -> Shown {
        let listed = fresh.iter().map(ToString::to_string).collect::<Vec<String>>().join(", ");
        Shown::said(format_args!("{} {listed}", Self::OVERRUN))
    }
}

impl<'ground, 'run, F: Files, S: Store> Observed<'ground, 'run, F, S> {
    pub fn new(ground: &'ground Ground<'run, F, S>, tasks: Option<Tasks>) -> Observed<'ground, 'run, F, S> {
        Observed { ground, tasks }
    }

    fn measured(&self, tape: &Tape<'_>, stopping: &Stopping) -> Result<Stop, Asked> {
        let store = self.ground.store();
        let last = stopping.said.clone().or_else(|| stopping.stored(store));
        let owners = store.read(OwnerHistory).ignoring(Ignored::Unanswered);
        let asked = last.as_ref().zip(owners.as_ref());
        let answers = match asked {
            Some((said, history)) => Answers::searched(tape, said, Moment::Stopping, history)?,
            None => None,
        };
        let reported: Vec<Body> = store.read(Overruns).ignoring(Ignored::Unanswered).unwrap_or_default();
        let fresh: Vec<Body> =
            self.tasks.iter().flat_map(Tasks::hung).filter(|task| reported.contains(task).not()).cloned().collect();
        let halt =
            fresh.first().map_or_else(|| self.tasks.as_ref().map_or(Halt::Live, Halt::from), |_first| Halt::Overrun);
        let queue = match halt {
            Halt::Stalled => self.queued(tape, owners.unwrap_or_default())?,
            Halt::Overrun | Halt::Live => None,
        };
        Ok(Stop { halt, fresh, answers, queue })
    }

    fn acted(&self, stop: Stop) -> Vec<Shown> {
        let Stop { halt, fresh, answers, queue } = stop;
        self.ground.store().write(Overran::from(fresh.clone())).ignoring(Ignored::Unanswered);
        let shown = queue.and_then(|drained| match drained {
            Drained::Unread(said) => Some(said),
            Drained::Read { file, queue: kept, changed_from, shown } => {
                changed_from.map(|_before| self.ground.queued(&file, &kept).ignoring(Ignored::Unrewritten));
                shown
            }
        });
        Stopping::lead(halt, &fresh).into_iter().chain(answers.as_ref().map(Shown::said)).chain(shown).collect()
    }

    fn queued(&self, tape: &Tape<'_>, owners: Vec<Said>) -> Result<Option<Drained>, Asked> {
        let local = self.ground.local();
        match local.queue.as_ref().map(|file| (file, self.ground.queue(file))) {
            Some((file, Ok(queue))) if queue.open().is_some() => {
                self.drained(tape, &local, file, &queue, owners).map(Some)
            }
            Some((_, Ok(_))) | None => Ok(None),
            Some((_file, Err(unread))) => Ok(Some(Drained::Unread(Shown::said(unread)))),
        }
    }

    fn drained(
        &self,
        tape: &Tape<'_>,
        local: &Local,
        file: &Given,
        queue: &Queue,
        owners: Vec<Said>,
    ) -> Result<Drained, Asked> {
        let listed = match local.checkout.as_ref().map(|checkout| self.ground.resolved(checkout)) {
            Some(checkout) => Hub::new(&checkout).landed(tape)?,
            None => None,
        };
        let landed = listed.unwrap_or_default();
        let drained = queue.clone().drained(&landed, |given| self.ground.kind(&self.ground.resolved(given)));
        let changed_from = (drained != *queue).then(|| queue.clone());
        let naming = Naming { ground: self.ground, specs: local.specs.as_ref(), owners };
        let shown = drained.open().map(|open| Shown::said(Queued { queue: open, landed: &landed, naming: &naming }));
        Ok(Drained::Read { file: file.clone(), queue: Box::new(drained), changed_from, shown })
    }
}

impl<F: Files, S: Store> Named for Naming<'_, '_, F, S> {
    fn spec(&self, cited: &Detail) -> Option<Line> {
        self.specs.and_then(|specs| self.ground.titled(specs, cited)).map(|heading| Line::new(heading.to_string()))
    }

    fn owner(&self, message: &MessageRef) -> Option<Line> {
        let prefix = message.inner();
        let said = self.owners.iter().find(|said| {
            let uuid = AsRef::<Uuid>::as_ref(*said).to_string();
            uuid.get(..prefix.len()) == Some(prefix.as_str())
        })?;
        let body: &Body = said.as_ref();
        Lines::from(body.read()).into_iter().next().map(Line::new)
    }
}

impl<F: Files, S: Store> Queued<'_, '_, '_, F, S> {
    const HEADER: &'static str = "Open items in the queue:";
}

impl<F: Files, S: Store> fmt::Display for Queued<'_, '_, '_, F, S> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(formatter, "{}", Self::HEADER)?;
        write!(formatter, "{}", self.queue.shown(self.landed, self.naming))
    }
}

impl From<Switch> for Continuation {
    fn from(active: Switch) -> Continuation {
        Continuation(match active {
            Switch::On => Some(Continuing),
            Switch::Off => None,
        })
    }
}
