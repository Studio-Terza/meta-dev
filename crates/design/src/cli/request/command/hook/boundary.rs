mod harness;

use std::collections::BTreeMap;
use std::fmt;
use std::ops::Not;

use console_ports::Shown;
use design_messages::{EndedTasks, LastSaid, Overran, Overruns, OwnerHistory, Said};
use dispatch_ports::Unanswered;
use file_ports::{Bytes, Files, Kind, Location};
use gh_ports::{Listed, PullList};
use grammar::lines::Lines;
use id_ports::{Uid, Unidentified, UserId};
use json_ports::{Fields, Json, JsonFailure, Switch};
use machine::{Driven, Edge, Ended, Next, Played, State, Tape};
use newtype::{Enumerated, Newtype, Ours, Serialize, Wrapping};
use store_ports::Store;
use timer_ports::Wall;
use transcript_ports::{Body, SessionId, Uuid};

use super::super::Ground;
use super::super::ingest::Ingest;
use super::answers::{Answers, Moment};
use super::reply::{Hook, Reply};
use crate::cli::failure::Failure;
use crate::cli::request::ignored::Ignored;
use crate::cli::request::{Detail, Given, Kept, Line, MessageRef, Named, Place, Queue};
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
struct Queued<'shown, 'ground, 'run, F: Files, S: Store> {
    queue: &'shown Queue,
    landed: &'shown [Listed],
    naming: &'shown Naming<'ground, 'run, F, S>,
}

#[derive(Debug)]
struct Naming<'ground, 'run, F: Files, S: Store> {
    ground: &'ground Ground<'run, F, S>,
    specs: Option<&'ground Given>,
    owners: &'ground [Said],
}

#[derive(Edge, Debug)]
#[edge(on = Option<Answers>, to = Measured<'ground, 'run, F, S>, by = Measuring::measured)]
struct Measuring<'ground, 'run, F: Files, S: Store> {
    ground: &'ground Ground<'run, F, S>,
    tasks: Option<Tasks>,
    owners: &'ground [Said],
}

#[derive(Next, Debug)]
enum Measured<'ground, 'run, F: Files, S: Store> {
    Draining(Draining<'ground, 'run, F, S>),
    Acted(Ended<Result<Reply<'static>, Failure>>),
}

#[derive(State, Debug)]
#[state(to = Ended<Result<Reply<'static>, Failure>>, by = Draining::drained)]
struct Draining<'ground, 'run, F: Files, S: Store> {
    #[asks]
    listed: PullList,
    stop: Stop,
    ground: &'ground Ground<'run, F, S>,
    owners: &'ground [Said],
    file: Given,
    queue: Queue,
}

#[derive(State, Debug)]
#[state(to = Ended<Result<Uttered, Failure>>, by = Identifying::identified)]
struct Identifying<'ground, 'run, F: Files, S: Store> {
    #[asks]
    user: UserId,
    ground: &'ground Ground<'run, F, S>,
}

#[derive(Debug)]
struct Stop {
    halt: Halt,
    fresh: Vec<Body>,
    answers: Option<Answers>,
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

    pub fn installed<F: Files, S: Store>(
        ground: &Ground<'_, F, S>,
        tape: Tape<'_>,
    ) -> Played<Result<Uttered, Failure>> {
        match ground.harness() {
            Some(configured) => Ended(Settings::written(ground, &ground.rendered(configured))).driven(tape),
            None => Identifying { user: UserId { directory: ground.workspace().inner().clone() }, ground }.driven(tape),
        }
    }

    fn written<F: Files, S: Store>(ground: &Ground<'_, F, S>, harness: &Given) -> Result<Uttered, Failure> {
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
        let settings = Settings::listed(HookEvent::VARIANTS, harness, configured.without(Settings::HOOKS));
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
        tape: Tape<'_>,
    ) -> Played<Result<Reply<'_>, Failure>> {
        let store = ground.store();
        let scratch = ground.kept(Kept::Agents);
        let prepared = ground.prepared(&scratch).and_then(|_made| Ingest::read(store, &ground.transcripts()));
        match prepared.and_then(|_tally| Ok(store.read(EndedTasks)?)) {
            Err(failure) => Ended(Err(failure)).driven(tape),
            Ok(ended) => match self.continuation.0 {
                Some(Continuing) => Ended(Ok(Reply::Pass(Outcome::Hooked(HookEvent::Stop)))).driven(tape),
                None => self.measured(ground, &scratch, &Stopped::from(ended), tape),
            },
        }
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

    fn measured<F: Files, S: Store>(
        &self,
        ground: &Ground<'_, F, S>,
        scratch: &Place,
        stopped: &Stopped,
        tape: Tape<'_>,
    ) -> Played<Result<Reply<'static>, Failure>> {
        let store = ground.store();
        let tasks = self.tasks(ground, tape.now()).map(|tasks| tasks.unstopped(stopped));
        let last = self.said.clone().or_else(|| self.stored(store));
        let owners = store.read(OwnerHistory).ignoring(Ignored::Unanswered);
        let measuring = Measuring { ground, tasks, owners: owners.as_deref().unwrap_or_default() };
        match last.as_ref().zip(owners.as_ref()) {
            Some((said, history)) => {
                Answers::searched(scratch, said, Moment::Stopping, history, measuring).driven(tape)
            }
            None => measuring.take(None).driven(tape),
        }
    }

    fn decided(lines: &[Shown]) -> Reply<'static> {
        let passed = Reply::Pass(Outcome::Hooked(HookEvent::Stop));
        let joined = || lines.iter().map(Shown::read).collect::<Vec<&str>>().join("\n");
        lines.first().map_or(passed, |_first| Reply::Block { reason: Shown::said(joined()) })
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

impl<'ground, 'run, F: Files, S: Store> Measuring<'ground, 'run, F, S> {
    fn measured(self, answers: Option<Answers>) -> Measured<'ground, 'run, F, S> {
        let Measuring { ground, tasks, owners } = self;
        let reported: Vec<Body> = ground.store().read(Overruns).ignoring(Ignored::Unanswered).unwrap_or_default();
        let fresh: Vec<Body> =
            tasks.iter().flat_map(Tasks::hung).filter(|task| reported.contains(task).not()).cloned().collect();
        let halt = fresh.first().map_or_else(|| tasks.as_ref().map_or(Halt::Live, Halt::from), |_first| Halt::Overrun);
        let stop = Stop { halt, fresh, answers };
        let local = ground.local();
        let queued = match halt {
            Halt::Stalled => local.queue.as_ref().map(|file| (file, ground.queue(file))),
            Halt::Overrun | Halt::Live => None,
        };
        let checkout = local.checkout.as_ref().map(|checkout| ground.resolved(checkout));
        match (queued, checkout) {
            (Some((file, Ok(queue))), Some(directory)) if queue.open().is_some() => Measured::Draining(Draining {
                listed: PullList { directory: directory.inner().clone() },
                stop,
                ground,
                owners,
                file: file.clone(),
                queue,
            }),
            (Some((file, Ok(queue))), None) => {
                let drained = Drained::read(ground, owners, file, &queue, &[]);
                Measured::Acted(Ended(Ok(stop.acted(ground, Some(drained)))))
            }
            (Some((_file, Err(unread))), _) => {
                Measured::Acted(Ended(Ok(stop.acted(ground, Some(Drained::Unread(Shown::said(unread)))))))
            }
            (Some((_, Ok(_))), Some(_)) | (None, _) => Measured::Acted(Ended(Ok(stop.acted(ground, None)))),
        }
    }
}

impl<F: Files, S: Store> Draining<'_, '_, F, S> {
    fn drained(self, listed: Result<Vec<Listed>, Unanswered<JsonFailure>>) -> Ended<Result<Reply<'static>, Failure>> {
        let landed = listed.ignoring(Ignored::Undrained).unwrap_or_default();
        let drained = Drained::read(self.ground, self.owners, &self.file, &self.queue, &landed);
        Ended(Ok(self.stop.acted(self.ground, Some(drained))))
    }
}

impl Stop {
    fn acted<F: Files, S: Store>(self, ground: &Ground<'_, F, S>, queue: Option<Drained>) -> Reply<'static> {
        let Stop { halt, fresh, answers } = self;
        ground.store().write(Overran::from(fresh.clone())).ignoring(Ignored::Unanswered);
        let shown = queue.and_then(|drained| match drained {
            Drained::Unread(said) => Some(said),
            Drained::Read { file, queue: kept, changed_from, shown } => {
                changed_from.map(|_before| ground.queued(&file, &kept).ignoring(Ignored::Unrewritten));
                shown
            }
        });
        let lines: Vec<Shown> =
            Stopping::lead(halt, &fresh).into_iter().chain(answers.as_ref().map(Shown::said)).chain(shown).collect();
        Stopping::decided(&lines)
    }
}

impl Drained {
    fn read<F: Files, S: Store>(
        ground: &Ground<'_, F, S>,
        owners: &[Said],
        file: &Given,
        queue: &Queue,
        landed: &[Listed],
    ) -> Drained {
        let local = ground.local();
        let drained = queue.clone().drained(landed, None, |given| ground.kind(&ground.resolved(given)));
        let changed_from = (drained != *queue).then(|| queue.clone());
        let naming = Naming { ground, specs: local.specs.as_ref(), owners };
        let shown = drained.open().map(|open| Shown::said(Queued { queue: open, landed, naming: &naming }));
        Drained::Read { file: file.clone(), queue: Box::new(drained), changed_from, shown }
    }
}

impl<F: Files, S: Store> Identifying<'_, '_, F, S> {
    fn identified(self, answered: Result<Uid, Unanswered<Unidentified>>) -> Ended<Result<Uttered, Failure>> {
        let user = answered.ignoring(Ignored::Unidentified).ok_or(Failure::Unidentified);
        let harness = user
            .map(|named| Given::new(Location::from(Settings::TEMPORARY).join(format!("{}{named}", Settings::HARNESS))));
        Ended(harness.and_then(|path| Settings::written(self.ground, &path)))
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
