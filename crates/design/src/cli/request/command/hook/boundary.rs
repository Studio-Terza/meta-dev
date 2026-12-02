mod harness;

use std::collections::BTreeMap;
use std::fmt;
use std::ops::Not;
use std::path::Path;

use design_messages::{EndedTasks, LastSaid, Overran, Overruns, OwnerHistory, Said};
use dispatch_ports::Unanswered;
use file_ports::{Bytes, Files, Kind};
use gh_ports::{Listed, PullList};
use grammar::lines::Lines;
use id_ports::{Uid, Unidentified, UserId};
use json_ports::{Fields, Json, JsonFailure};
use machine::{Driven, Edge, Ended, Next, Played, State, Tape};
use newtype::{Enumerated, Newtype, Ours, Serialize};
use store_ports::Store;
use timer_ports::Wall;
use transcript_ports::{Body, SessionId, Uuid};

use super::super::Ground;
use super::super::ingest::Ingest;
use super::answers::{Answers, Moment};
use super::reply::{Hook, Reply};
use crate::cli::failure::Failure;
use crate::cli::request::ignored::Ignored;
use crate::cli::request::{Detail, Kept, Named, Queue, Rooted};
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
    specs: Option<&'ground Rooted>,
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
    file: Rooted,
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
    Unread(String),
    Read { file: Rooted, queue: Box<Queue>, changed_from: Option<Queue>, shown: Option<String> },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Continuing;

#[derive(serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(from = "bool")]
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
            Some(configured) => Ended(Settings::written(ground, ground.rendered(configured))).driven(tape),
            None => Identifying { user: UserId { directory: ground.workspace().to_path_buf() }, ground }.driven(tape),
        }
    }

    fn written<F: Files, S: Store>(ground: &Ground<'_, F, S>, harness: &Path) -> Result<Uttered, Failure> {
        let file = ground.kept(Kept::Settings);
        let configured: Fields = match ground.kind(&file) {
            Kind::Missing => Fields::default(),
            Kind::File | Kind::Directory | Kind::Link => {
                let text = ground.files().read_text(&file).map_err(Failure::Unsaved)?;
                Json::read(text.as_ref()).map_err(Failure::Unsettled)?
            }
        };
        let settings = Settings::listed(HookEvent::VARIANTS, harness, configured.without(Settings::HOOKS));
        let written = Json::Pretty.written(&settings).map_err(Failure::Render)?;
        file.parent().map(|directory| ground.prepared(directory)).transpose()?;
        ground.files().write(&file, Bytes::new(format!("{written}\n").into_bytes())).map_err(Failure::Unsaved)?;
        Ok(Uttered::silent(Ok(Outcome::Settings)))
    }

    fn listed(events: &[HookEvent], harness: &Path, rest: Fields) -> Settings {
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

    fn handler(event: HookEvent, matcher: Option<Tool>, harness: &Path) -> Handler {
        Handler {
            kind: Handling::Command,
            command: Command(format!(
                "design --workspace \"$CLAUDE_PROJECT_DIR\" --harness \"{}\" hook {event}",
                harness.display()
            )),
            timeout: Seconds(Settings::seconds(event, matcher)),
        }
    }

    const fn seconds(event: HookEvent, matcher: Option<Tool>) -> u32 {
        match event {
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
        }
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
        scratch: &Path,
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

    fn decided(lines: &[String]) -> Reply<'static> {
        let passed = Reply::Pass(Outcome::Hooked(HookEvent::Stop));
        lines.first().map_or(passed, |_first| Reply::Block { reason: lines.join("\n") })
    }

    fn stored(&self, store: &impl Store) -> Option<Body> {
        let session = self.session.clone()?;
        store.read(LastSaid::from(session)).ignoring(Ignored::Unanswered).flatten()
    }

    fn lead(halt: Halt, fresh: &[Body]) -> Option<String> {
        match halt {
            Halt::Overrun => Some(Self::overran(fresh)),
            Halt::Stalled => Some(Self::STALLED.to_owned()),
            Halt::Live => None,
        }
    }

    fn overran(fresh: &[Body]) -> String {
        format!("{} {}", Self::OVERRUN, fresh.iter().map(ToString::to_string).collect::<Vec<String>>().join(", "))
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
        let checkout = local.checkout.as_ref().map(|checkout| ground.resolved(checkout.as_ref()));
        match (queued, checkout) {
            (Some((file, Ok(queue))), Some(directory)) if queue.open().is_some() => Measured::Draining(Draining {
                listed: PullList { directory },
                stop,
                ground,
                owners,
                file: file.clone(),
                queue,
            }),
            (Some((file, Ok(queue))), None) if queue.open().is_some() => {
                let drained = Drained::read(ground, owners, file, &queue, &[]);
                Measured::Acted(Ended(Ok(stop.acted(ground, Some(drained)))))
            }
            (Some((_file, Err(unread))), _) => {
                Measured::Acted(Ended(Ok(stop.acted(ground, Some(Drained::Unread(unread.to_string()))))))
            }
            (Some((_, Ok(_))) | None, _) => Measured::Acted(Ended(Ok(stop.acted(ground, None)))),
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
        let lines: Vec<String> = Stopping::lead(halt, &fresh)
            .into_iter()
            .chain(answers.as_ref().map(Answers::to_string))
            .chain(shown)
            .collect();
        Stopping::decided(&lines)
    }
}

impl Drained {
    fn read<F: Files, S: Store>(
        ground: &Ground<'_, F, S>,
        owners: &[Said],
        file: &Rooted,
        queue: &Queue,
        landed: &[Listed],
    ) -> Drained {
        let local = ground.local();
        let drained = queue.clone().drained(landed, |path| ground.kind(path));
        let changed_from = (drained != *queue).then(|| queue.clone());
        let naming = Naming { ground, specs: local.specs.as_ref(), owners };
        let shown = drained.open().map(|open| Queued { queue: open, landed, naming: &naming }.to_string());
        Drained::Read { file: file.clone(), queue: Box::new(drained), changed_from, shown }
    }
}

impl<F: Files, S: Store> Identifying<'_, '_, F, S> {
    fn identified(self, answered: Result<Uid, Unanswered<Unidentified>>) -> Ended<Result<Uttered, Failure>> {
        let user = answered.ignoring(Ignored::Unidentified).ok_or(Failure::Unidentified);
        let harness = user.map(|named| Path::new(Settings::TEMPORARY).join(format!("{}{named}", Settings::HARNESS)));
        Ended(harness.and_then(|path| Settings::written(self.ground, &path)))
    }
}

impl<F: Files, S: Store> Named for Naming<'_, '_, F, S> {
    fn spec(&self, cited: &Detail) -> Option<String> {
        self.specs.and_then(|specs| self.ground.titled(specs, cited)).map(|heading| heading.to_string())
    }

    fn owner(&self, message: &str) -> Option<String> {
        let said = self.owners.iter().find(|said| {
            let uuid = AsRef::<Uuid>::as_ref(*said).to_string();
            uuid.get(..message.len()) == Some(message)
        })?;
        let body: &Body = said.as_ref();
        Lines::from(body.as_ref()).into_iter().next()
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

impl From<bool> for Continuation {
    fn from(active: bool) -> Continuation {
        Continuation(active.then_some(Continuing))
    }
}
