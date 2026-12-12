use std::collections::BTreeMap;
use std::iter;
use std::ops::Not;

use console_ports::Shown;
use design_messages::{EndedTasks, LastSaid, Overran, Overruns, OwnerHistory, Said};
use design_ports::{Agent, AgentLoad, AgentUnload};
use dispatch_ports::{Ran, Unanswered};
use file_ports::{Kind, Location, Text};
use gh_ports::{Listed, PullList};
use grammar::lines::Lines;
use id_ports::{Uid, Unidentified, UserId};
use json_ports::{Fields, Json, JsonFailure, Switch};
use machine::{
    Answerer, Boxed, Commit, Driven, Edge, Ended, Fetch, File, List, Lock, Make, Next, Played, Read, Refusal, Stat,
    State, Tail, Tailed, Tape, Write, Written,
};
use newtype::{Enumerated, Newtype, Ours, Serialize, Wrapping};
use toml_ports::Toml;
use transcript_ports::{Body, SessionId, TaskId, Uuid};

use super::super::Ground;
use super::super::emit::{Applied, Emitted, Locked, Rewriting, Taken};
use super::super::harness::{Halt, Harness, Listing, Output, Stopped, Task, Tasks, Watch};
use super::super::ingest::{Ingest, Tally};
use super::answers::{Answers, Moment};
use super::reply::{Hook, Reply};
use super::tree::{Grove, Looked, Looking, Tree};
use crate::cli::failure::Failure;
use crate::cli::request::persistence::Persistence;
use crate::cli::request::{Detail, Given, Homed, Kept, Line, Local, MessageRef, Named, Origin, Place, Queue, Spec};
use crate::cli::uttered::Uttered;
use crate::{HookEvent, Outcome};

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

#[derive(Edge, Debug)]
#[edge(on = Result<Tally, Failure>, to = Ingested<'ground>, by = Opening::opened)]
struct Opening<'ground> {
    stopping: &'ground Stopping,
    ground: &'ground Ground,
}

#[derive(Next, Debug)]
enum Ingested<'ground> {
    Gathering(Gathering<'ground>),
    Ended(Ended<Result<Reply<'static>, Failure>>),
}

#[derive(Next, Debug)]
enum Gathered<'ground> {
    Tailing(Boxed<Tailing<'ground>>),
    Ended(Ended<Result<Reply<'static>, Failure>>),
}

#[derive(Debug)]
struct Stop<'ground> {
    ground: &'ground Ground,
    local: Local,
    owners: Vec<Said>,
    said: Option<Body>,
    watch: Watch,
    fresh: Vec<Body>,
    lines: Vec<Shown>,
    unlooked: Vec<Unlooked>,
}

#[derive(serde::Serialize, Ours, strum::IntoStaticStr, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
enum Unlooked {
    #[strum(serialize = "The stop hook could not read the last message of this session, so nothing here is paired \
                         with what the owner answered.")]
    Said,
    #[strum(serialize = "The stop hook could not read the owner's messages, so no earlier ruling of theirs is \
                         searched for this stop.")]
    Owners,
    #[strum(serialize = "The stop hook could not read the reports of overran agents, so an agent already reported \
                         may be reported again.")]
    Overruns,
    #[strum(serialize = "The stop hook could not read the output of a running agent, so whether it has stalled is \
                         unknown.")]
    Tasks,
    #[strum(serialize = "The stop hook could not list the open pull requests, so no queue item is closed by a merge \
                         here.")]
    Pulls,
    #[strum(serialize = "The stop hook could not read a spec file the queue cites, so its details are shown with no \
                         heading and the scheduler names no next detail.")]
    Specs,
    #[strum(serialize = "The stop hook could not write the drained queue back, so the queue is left as it was and \
                         the next stop drains it again.")]
    Queue,
    #[strum(serialize = "The stop hook could not record this stop, so recall measures nothing for it.")]
    Record,
    #[strum(serialize = "The stop hook could not render a queue item as JSON, so the listing above leaves it out.")]
    Unencoded,
}

#[derive(Debug)]
struct Queueing {
    shown: Shown,
    unencoded: Option<Unlooked>,
}

impl Unlooked {
    fn shown(self) -> Shown {
        Shown::said(<&'static str>::from(self))
    }
}

#[derive(Edge, Debug)]
#[edge(on = Answers, to = Measured<'ground>, by = Measuring::measured)]
struct Measuring<'ground> {
    stop: Stop<'ground>,
    halt: Halt,
}

#[derive(Next, Debug)]
enum Measured<'ground> {
    Ended(Ended<Result<Reply<'static>, Failure>>),
    Locking(Locking<'ground>),
    Draining(Draining<'ground>),
    Settling(Settling<'ground>),
    Rewriting(Rewriting<Finishing>),
}

#[derive(Edge, Debug)]
#[edge(on = Applied, to = Ended<Result<Reply<'static>, Failure>>, by = Finishing::finished)]
struct Finishing {
    lines: Vec<Shown>,
}

#[derive(Ours, Debug, serde::Serialize)]
struct Scheduled {
    next: Detail,
    title: Option<Line>,
}

#[derive(Debug)]
struct Queued<'shown> {
    queue: &'shown Queue,
    landed: &'shown [Listed],
    naming: &'shown Naming<'shown>,
    next: Option<Detail>,
}

#[derive(Debug)]
struct Naming<'shown> {
    specs: Vec<Spec>,
    owners: &'shown [Said],
}

#[derive(Next, Debug)]
enum Identified<'ground> {
    Locating(Locating<'ground>),
    Ended(Ended<Result<Uttered, Failure>>),
}

#[derive(Next, Debug)]
enum Saved {
    Saving(Saving),
    Rewriting(Rewriting<Clearing>),
}

#[derive(Edge, Debug)]
#[edge(on = Applied, to = Cleared, by = Clearing::cleared)]
struct Clearing {
    saved: Result<Launch, Failure>,
}

#[derive(Debug)]
struct Launch {
    agent: Location,
    directory: Location,
}

#[derive(Next, Debug)]
enum Cleared {
    Ended(Ended<Result<Uttered, Failure>>),
    Unloading(Unloading),
}

#[derive(State, Debug)]
#[state(Next = Loading, by = Settings::unloading)]
struct Unloading {
    #[asks]
    unload: AgentUnload,
    load: AgentLoad,
}

#[derive(State, Debug)]
#[state(Next = Ended<Result<Uttered, Failure>>, by = Settings::loading)]
struct Loading {
    #[asks]
    load: AgentLoad,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Continuing;

#[derive(serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(from = "Switch")]
struct Continuation(Option<Continuing>);

#[derive(State, Debug)]
#[state(Next = Rewriting<Clearing>, by = Settings::saving)]
struct Saving {
    #[asks]
    folder: Option<Make>,
    #[asks]
    settings: Write,
    #[asks]
    agents: Option<Make>,
    #[asks]
    agent: Write,
    launch: Launch,
    held: Option<Locked>,
    before: Option<Queue>,
}

#[derive(State, Debug)]
#[state(Next = Reading<'ground>, by = Identified::locating)]
struct Locating<'ground> {
    #[asks]
    local: Read,
    ground: &'ground Ground,
    harness: Given,
}

#[derive(State, Debug)]
#[state(Next = Saved, by = Identified::reading)]
struct Reading<'ground> {
    #[asks]
    lock: Option<Lock>,
    #[asks]
    queue: Option<Read>,
    #[asks]
    read: Read,
    ground: &'ground Ground,
    harness: Given,
    queued: Option<Place>,
    local: Result<Local, Failure>,
}

#[derive(State, Debug)]
#[state(Next = Identified<'ground>, by = Identified::identifying)]
struct Identifying<'ground> {
    #[asks]
    user: UserId,
    ground: &'ground Ground,
}

#[derive(State, Debug)]
#[state(Next = Gathered<'ground>, by = Measuring::gathering)]
struct Gathering<'ground> {
    #[asks]
    ended: Fetch<EndedTasks>,
    #[asks]
    last: Option<Fetch<LastSaid>>,
    #[asks]
    owners: Fetch<OwnerHistory>,
    #[asks]
    local: Read,
    #[asks]
    folders: Vec<List>,
    stopping: &'ground Stopping,
    ground: &'ground Ground,
}

#[derive(State, Debug)]
#[state(Next = Looked<Measuring<'ground>>, by = Measuring::tailing)]
struct Tailing<'ground> {
    #[asks]
    tails: Vec<Tail>,
    #[asks]
    overruns: Fetch<Overruns>,
    #[asks]
    scratch: Make,
    #[asks]
    tree: Read,
    outputs: Option<Vec<Output>>,
    stopped: Stopped,
    stop: Stop<'ground>,
}

#[derive(State, Debug)]
#[state(Next = Measured<'ground>, by = Measuring::locking)]
struct Locking<'ground> {
    #[asks]
    lock: Lock,
    #[asks]
    read: Read,
    stop: Stop<'ground>,
    file: Place,
}

#[derive(State, Debug)]
#[state(Next = Settling<'ground>, by = Measuring::draining)]
struct Draining<'ground> {
    #[asks]
    listed: PullList,
    stop: Stop<'ground>,
    held: Locked,
    queue: Queue,
}

#[derive(State, Debug)]
#[state(Next = Rewriting<Finishing>, by = Measuring::settling)]
struct Settling<'ground> {
    #[asks]
    stats: Vec<Stat>,
    #[asks]
    specs: Vec<Read>,
    stop: Stop<'ground>,
    held: Locked,
    queue: Queue,
    landed: Vec<Listed>,
}

impl Settings {
    const HOOKS: &'static str = "hooks";
    const TEMPORARY: &'static str = "/private/tmp";
    const HARNESS: &'static str = "claude-";

    pub fn installed<A: Answerer>(ground: &Ground, tape: Tape<A>) -> Played<Result<Uttered, Failure>> {
        match ground.harness() {
            Some(configured) => Settings::begun(ground, ground.rendered(configured)).driven(tape),
            None => Identifying { user: UserId { directory: ground.workspace().inner().clone() }, ground }.driven(tape),
        }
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

    fn begun(ground: &Ground, harness: Given) -> Locating<'_> {
        Locating { local: Read(ground.kept(Kept::Local).file()), ground, harness }
    }

    fn saving(
        state: Saving,
        made: Option<Result<Written, Refusal>>,
        wrote: Result<Written, Refusal>,
        folded: Option<Result<Written, Refusal>>,
        listed: Result<Written, Refusal>,
    ) -> Rewriting<Clearing> {
        let Saving { held, before, launch, .. } = state;
        let settled = made.unwrap_or(Ok(Written)).and(wrote);
        let listing = folded.unwrap_or(Ok(Written)).and(listed);
        let saved = settled.and(listing).map(|_saved| launch).map_err(Failure::Unsaved);
        let emitted = match (held, before.filter(|_queue| saved.is_ok())) {
            (Some(locked), Some(queue)) => locked.rewritten(&queue, &queue.clone().installed()),
            (locked, _queue) => Locked::released(locked),
        };
        emitted.applied(Clearing { saved })
    }

    fn unloading(state: Unloading, _unloaded: Option<Ran>) -> Loading {
        Loading { load: state.load }
    }

    fn loading(_state: Loading, loaded: Option<Ran>) -> Ended<Result<Uttered, Failure>> {
        Ended(match loaded {
            Some(Ran::Succeeded(_printed)) => Ok(Uttered::silent(Ok(Outcome::Settings))),
            Some(Ran::Failed(..) | Ran::Overdue) | None => Err(Failure::Unlaunched),
        })
    }
}

impl Clearing {
    fn cleared(self, applied: Applied) -> Cleared {
        match self.saved.and_then(|launch| applied.queued.map(|()| launch)) {
            Ok(Launch { agent, directory }) => {
                let unload = AgentUnload { agent: agent.clone(), directory: directory.clone() };
                Cleared::Unloading(Unloading { unload, load: AgentLoad { agent, directory } })
            }
            Err(failure) => Cleared::Ended(Ended(Err(failure))),
        }
    }
}

impl<'ground> Identified<'ground> {
    fn locating(state: Locating<'ground>, read: Result<Text, Refusal>) -> Reading<'ground> {
        let Locating { ground, harness, .. } = state;
        let local = Local::heard(read);
        let queued = match &local {
            Ok(configured) => configured.queue.as_ref().map(|file| ground.resolved(file)),
            Err(_unconfigured) => None,
        };
        let (lock, queue) =
            (queued.as_ref().map(|file| Lock(file.file())), queued.as_ref().map(|file| Read(file.file())));
        Reading { lock, queue, read: Read(ground.kept(Kept::Settings).file()), ground, harness, queued, local }
    }

    fn reading(
        state: Reading<'ground>,
        locked: Option<Result<Written, Refusal>>,
        unread: Option<Result<Text, Refusal>>,
        read: Result<Text, Refusal>,
    ) -> Saved {
        let Reading { ground, harness, queued, local, .. } = state;
        let file = ground.kept(Kept::Settings);
        let opened = queued.zip(locked.zip(unread)).map(|(place, (lock, queue))| Locked::held(place, lock, queue));
        let (held, before) =
            opened.map_or((None, Ok(None)), |Taken { locked: holding, queue }| (Some(holding), queue.map(Some)));
        let configured = match read {
            Ok(text) => Json::read(text.read()).map_err(Failure::Unsettled),
            Err(Refusal::Missing) => Ok(Fields::default()),
            Err(refused) => Err(Failure::Unsaved(refused)),
        };
        let workspace = ground.workspace().inner().clone();
        let rendered = before.and_then(|queue| {
            let _read: Local = local?;
            let fields = configured?;
            let listed = Settings::listed(HookEvent::VARIANTS, &harness, fields.without(Settings::HOOKS));
            let path = ground.searched().ok_or(Failure::Pathless)?;
            let agent = Agent::reconciling(workspace.clone(), path).listed().map_err(Failure::Unlisted)?;
            Ok((queue, Json::Pretty.written(&listed).map_err(Failure::Render)?, agent))
        });
        match rendered {
            Ok((queue, written, listed)) => {
                let folder = file.parent().map(|directory| Make(directory.file()));
                let settings = Write(file.file(), Text::new(format!("{written}\n")));
                let place = ground.homed(Homed::Agent);
                let agents = place.parent().map(|directory| Make(directory.file()));
                let agent = Write(place.file(), listed);
                let launch = Launch { agent: place.inner().clone(), directory: workspace };
                Saved::Saving(Saving { folder, settings, agents, agent, launch, held, before: queue })
            }
            Err(failure) => Saved::Rewriting(Locked::released(held).applied(Clearing { saved: Err(failure) })),
        }
    }

    fn identifying(
        Identifying { ground, .. }: Identifying<'ground>,
        answered: Result<Uid, Unanswered<Unidentified>>,
    ) -> Identified<'ground> {
        let user = match answered {
            Ok(named) => Ok(named),
            Err(_unidentified) => Err(Failure::Unidentified),
        };
        let harness = user
            .map(|named| Given::new(Location::from(Settings::TEMPORARY).join(format!("{}{named}", Settings::HARNESS))));
        match harness {
            Ok(path) => Identified::Locating(Settings::begun(ground, path)),
            Err(failure) => Identified::Ended(Ended(Err(failure))),
        }
    }
}

impl Hook for Stopping {
    fn answered<'hook, A: Answerer>(
        &'hook self,
        ground: &'hook Ground,
        tape: Tape<A>,
    ) -> Played<Result<Reply<'hook>, Failure>> {
        Ingest::begun(ground, Persistence::File, Opening { stopping: self, ground }).driven(tape)
    }
}

impl Stopping {
    const STALLED: &'static str =
        "Nothing is running: no background shell or agent will wake you, so the turn has stalled.";
    const OVERRUN: &'static str =
        "OVERRUN: these background tasks ran 20 minutes without finishing or writing output; check and stop them:";

    fn decided(lines: &[Shown]) -> Reply<'static> {
        let passed = Reply::Pass(Outcome::Hooked(HookEvent::Stop));
        let joined = || lines.iter().map(Shown::read).collect::<Vec<&str>>().join("\n");
        lines.first().map_or(passed, |_first| Reply::Block { reason: Shown::said(joined()) })
    }

    fn lead(halt: Halt, fresh: &[Body]) -> Option<Shown> {
        match halt {
            Halt::Overrun => Some(Self::overran(fresh)),
            Halt::Stalled => Some(Shown::said(Self::STALLED)),
            Halt::Live => None,
        }
    }

    fn watch(&self, local: &Local) -> Watch {
        let named = local.work.as_ref().map(|worker| &worker.session);
        let woken = named.zip(self.session.as_ref()).filter(|(work, session)| work == session);
        woken.map_or(Watch::Tasks, |_woken| Watch::Reconciler)
    }

    fn overran(fresh: &[Body]) -> Shown {
        let listed = fresh.iter().map(ToString::to_string).collect::<Vec<String>>().join(", ");
        Shown::said(format_args!("{} {listed}", Self::OVERRUN))
    }
}

impl<'ground> Opening<'ground> {
    fn opened(self, ingested: Result<Tally, Failure>) -> Ingested<'ground> {
        let Opening { stopping, ground } = self;
        match (ingested, stopping.continuation.0) {
            (Err(failure), _continuing) => Ingested::Ended(Ended(Err(failure))),
            (Ok(_tally), Some(Continuing)) => Ingested::Ended(Ended(Ok(Reply::Pass(Outcome::Hooked(HookEvent::Stop))))),
            (Ok(_tally), None) => {
                let last = stopping
                    .said
                    .is_none()
                    .then(|| stopping.session.clone().map(|session| Fetch(LastSaid::from(session))))
                    .flatten();
                let folders = stopping
                    .session
                    .as_ref()
                    .map_or_default(|session| Harness::folders(ground.harness(), &ground.transcript(session)));
                let ended = Fetch(EndedTasks);
                let (owners, local) = (Fetch(OwnerHistory), Read(ground.kept(Kept::Local).file()));
                Ingested::Gathering(Gathering { ended, last, owners, local, folders, stopping, ground })
            }
        }
    }
}

impl<'ground> Measuring<'ground> {
    fn gathering(
        Gathering { stopping, ground, .. }: Gathering<'ground>,
        finished: Result<Vec<TaskId>, Refusal>,
        stored: Option<Result<Option<Body>, Refusal>>,
        history: Result<Vec<Said>, Refusal>,
        configured: Result<Text, Refusal>,
        listed: Vec<Result<Vec<File>, Refusal>>,
    ) -> Gathered<'ground> {
        match finished.map_err(Failure::Refused) {
            Ok(ended) => {
                let local = match Local::heard(configured) {
                    Ok(local) => local,
                    Err(failure) => return Gathered::Ended(Ended(Err(failure))),
                };
                let read = stopping.session.as_ref().map(|_session| Harness::outputs(listed));
                let unlisted =
                    read.as_ref().filter(|outputs| outputs.listing == Listing::Partial).map(|_partial| Unlooked::Tasks);
                let outputs = read.map(|outputs| outputs.listed);
                let (last, unsaid) = match stored {
                    Some(Ok(body)) => (body, None),
                    Some(Err(_unread)) => (None, Some(Unlooked::Said)),
                    None => (None, None),
                };
                let (owners, unheard) = match history {
                    Ok(said) => (said, None),
                    Err(_unread) => (Vec::new(), Some(Unlooked::Owners)),
                };
                let said = stopping.said.clone().or(last);
                let watch = stopping.watch(&local);
                let unlooked = unsaid.into_iter().chain(unheard).chain(unlisted).collect();
                let stop = Stop { ground, local, owners, said, watch, fresh: Vec::new(), lines: Vec::new(), unlooked };
                Gathered::Tailing(Boxed::new(Tailing {
                    tails: outputs.iter().flatten().map(Output::tail).collect(),
                    overruns: Fetch(Overruns),
                    scratch: Make(ground.kept(Kept::Agents).file()),
                    tree: Read(ground.kept(Kept::Tree).file()),
                    outputs,
                    stopped: Stopped::from(ended),
                    stop,
                }))
            }
            Err(failure) => Gathered::Ended(Ended(Err(failure))),
        }
    }

    fn tailing(
        state: Tailing<'ground>,
        tails: Vec<Result<Tailed, Refusal>>,
        overran: Result<Vec<Body>, Refusal>,
        made: Result<Written, Refusal>,
        planted: Result<Text, Refusal>,
    ) -> Looked<Measuring<'ground>> {
        let Tailing { outputs, stopped, stop, .. } = state;
        let (reported, unreported) = match overran {
            Ok(bodies) => (bodies, None),
            Err(_unread) => (Vec::new(), Some(Unlooked::Overruns)),
        };
        let untailed = tails.iter().any(Result::is_err).then_some(Unlooked::Tasks);
        let tasks = outputs.map(|listed| {
            let read = listed.into_iter().zip(tails).filter_map(|(output, tail)| match tail {
                Ok(Tailed { bytes, aged }) => Task::new(output, &bytes, aged),
                Err(_untailed) => None,
            });
            read.collect::<Tasks>().unstopped(&stopped)
        });
        let fresh: Vec<Body> =
            tasks.iter().flat_map(Tasks::hung).filter(|task| reported.contains(task).not()).cloned().collect();
        let halt = fresh
            .first()
            .map_or_else(|| tasks.as_ref().map_or(Halt::Live, Halt::from), |_first| Halt::Overrun)
            .watched(stop.watch);
        let history = stop.owners.clone();
        let (scratch, file) = (stop.ground.kept(Kept::Agents), stop.ground.kept(Kept::Tree));
        let said = stop.said.clone();
        let unlooked = stop.unlooked.iter().copied().chain(unreported).chain(untailed).collect();
        let measuring = Measuring { stop: Stop { fresh, unlooked, ..stop }, halt };
        match (made, said) {
            (Err(refused), _said) => Looked::Found(Measured::Ended(Ended(Err(Failure::Refused(refused))))),
            (Ok(_made), Some(last)) => {
                let looking = Looking {
                    scratch: &scratch,
                    said: &last,
                    moment: Moment::Stopping,
                    history: &history,
                    file: &file,
                };
                Grove::looked(looking, Tree::read(planted), measuring)
            }
            (Ok(_made), None) => Looked::Found(measuring.take(Answers::none())),
        }
    }

    fn measured(self, answers: Answers) -> Measured<'ground> {
        let Measuring { stop: Stop { ground, local, owners, said, watch, fresh, unlooked, .. }, halt } = self;
        let lines = Stopping::lead(halt, &fresh).into_iter().chain(answers.shown()).collect();
        let queued = local.queue.as_ref().filter(|_queued| halt == Halt::Stalled).map(|file| ground.resolved(file));
        let stop = Stop { ground, local, owners, said, watch, fresh, lines, unlooked };
        match queued {
            Some(file) => Measured::Locking(Locking { lock: Lock(file.file()), read: Read(file.file()), stop, file }),
            None => Measured::Rewriting(stop.finished(None, Emitted::default())),
        }
    }

    fn locking(
        state: Locking<'ground>,
        locked: Result<Written, Refusal>,
        read: Result<Text, Refusal>,
    ) -> Measured<'ground> {
        let Locking { stop, file, .. } = state;
        let Taken { locked: held, queue: opened } = Locked::held(file, locked, read);
        let origin = stop.local.origin(|given| stop.ground.resolved(given));
        match (opened, origin) {
            (Ok(queue), Some(Origin { checkout, repository })) if queue.open().is_some() => {
                Measured::Draining(Draining {
                    listed: PullList { repository, directory: checkout.inner().clone() },
                    stop,
                    held,
                    queue,
                })
            }
            (Ok(queue), None) => Measured::Settling(stop.settling(held, queue, Vec::new())),
            (Err(unread), _) => {
                Measured::Rewriting(stop.finished(Some(Shown::said(unread)), Locked::released(Some(held))))
            }
            (Ok(_queue), Some(_origin)) => Measured::Rewriting(stop.finished(None, Locked::released(Some(held)))),
        }
    }
}

impl<'ground> Stop<'ground> {
    fn settling(self, held: Locked, queue: Queue, landed: Vec<Listed>) -> Settling<'ground> {
        let stats = queue.directories().iter().map(|directory| Stat(self.ground.resolved(directory).file())).collect();
        let specs = self.specs(&queue).iter().map(|spec| Read(self.ground.resolved(spec).file())).collect();
        Settling { stats, specs, stop: self, held, queue, landed }
    }

    fn specs(&self, queue: &Queue) -> Vec<Given> {
        self.local.specs.as_ref().map_or_default(|folder| queue.specs(folder))
    }

    fn finished(self, shown: Option<Shown>, emitted: Emitted) -> Rewriting<Finishing> {
        let commits = vec![Commit::of(Overran::from(self.fresh))];
        let told = self.unlooked.iter().copied().map(Unlooked::shown);
        let lines = self.lines.into_iter().chain(shown).chain(told).collect();
        emitted.committed(commits).applied(Finishing { lines })
    }
}

impl<'ground> Measuring<'ground> {
    fn draining(state: Draining<'ground>, listed: Result<Vec<Listed>, Unanswered<JsonFailure>>) -> Settling<'ground> {
        let Draining { stop, held, queue, .. } = state;
        let (landed, undrained) = match listed {
            Ok(pulls) => (pulls, None),
            Err(_unread) => (Vec::new(), Some(Unlooked::Pulls)),
        };
        let unlooked = stop.unlooked.iter().copied().chain(undrained).collect();
        Stop { unlooked, ..stop }.settling(held, queue, landed)
    }

    fn settling(state: Settling<'ground>, kinds: Vec<Kind>, specs: Vec<Result<Text, Refusal>>) -> Rewriting<Finishing> {
        let Settling { stop, held, queue, landed, .. } = state;
        let gone: BTreeMap<Given, Kind> = queue.directories().into_iter().zip(kinds).collect();
        let drained = queue.clone().drained(&landed, None, |given| gone.get(given).copied().unwrap_or(Kind::File));
        let typed: Vec<Option<Spec>> = specs
            .into_iter()
            .map(|text| match text {
                Ok(read) => Toml::read::<Spec>(read.read()).into_iter().next(),
                Err(_unread) => None,
            })
            .collect();
        let untitled = typed.iter().any(Option::is_none).then_some(Unlooked::Specs);
        let naming = Naming { specs: typed.into_iter().flatten().collect(), owners: &stop.owners };
        let next = drained.next(&naming.specs, &landed);
        let listed = drained.open().map(|open| Queued { queue: open, landed: &landed, naming: &naming, next }.shown());
        let unencoded = listed.as_ref().and_then(|listing| listing.unencoded);
        let shown = listed.map(|listing| listing.shown);
        let unlooked = stop.unlooked.iter().copied().chain(untitled).chain(unencoded).collect();
        Stop { unlooked, ..stop }.finished(shown, held.rewritten(&queue, &drained))
    }
}

impl Finishing {
    fn finished(self, applied: Applied) -> Ended<Result<Reply<'static>, Failure>> {
        let Applied { queued, stored } = applied;
        let unwritten = match queued {
            Ok(()) => None,
            Err(_unwritten) => Some(Unlooked::Queue),
        };
        let unrecorded = match stored {
            Ok(()) => None,
            Err(_unrecorded) => Some(Unlooked::Record),
        };
        let told = unwritten.into_iter().chain(unrecorded).map(Unlooked::shown);
        let lines: Vec<Shown> = self.lines.into_iter().chain(told).collect();
        Ended(Ok(Stopping::decided(&lines)))
    }
}

impl Named for Naming<'_> {
    fn spec(&self, cited: &Detail) -> Option<Line> {
        cited.heading(&self.specs).map(|heading| Line::new(heading.to_string()))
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

impl Queued<'_> {
    const HEADER: &'static str = "Open items in the queue, then the scheduler's next detail, as JSON lines:";

    fn shown(&self) -> Queueing {
        let open = self.queue.listed(self.landed, self.naming);
        let items = open.iter().map(|item| Json::Compact.written(item));
        let scheduled = self.next.iter().map(|next| Scheduled { next: next.clone(), title: self.naming.spec(next) });
        let written: Vec<Result<String, JsonFailure>> =
            items.chain(scheduled.map(|next| Json::Compact.written(&next))).collect();
        let unencoded = written.iter().any(Result::is_err).then_some(Unlooked::Unencoded);
        let encoded = written.iter().filter_map(|line| match line {
            Ok(json) => Some(format!("{json}\n")),
            Err(_unencoded) => None,
        });
        let headed = iter::once(format!("{}\n", Queued::HEADER));
        let lines = headed.chain(encoded);
        Queueing { shown: Shown::said(lines.collect::<Vec<String>>().concat()), unencoded }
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
