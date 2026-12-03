mod harness;

use std::collections::BTreeMap;
use std::ops::Not;

use console_ports::Shown;
use design_messages::{EndedTasks, LastSaid, Overran, Overruns, OwnerHistory, Said};
use dispatch_ports::Unanswered;
use file_ports::{Kind, Location, Text};
use gh_ports::{Listed, PullList};
use grammar::lines::Lines;
use id_ports::{Uid, Unidentified, UserId};
use invariants::Ignoring;
use json_ports::{Fields, Json, JsonFailure, Switch};
use machine::{
    Age, Aged, Answerer, Boxed, Commit, Driven, Edge, Ended, Fetch, File, List, Lock, Make, Next, Played, Read,
    Refusal, Stat, Tail, Tailed, Tape, Write, Written, steps,
};
use newtype::{Enumerated, Newtype, Ours, Serialize, Wrapping};
use toml_ports::Toml;
use transcript_ports::{Body, SessionId, TaskId, Uuid};

use super::super::Ground;
use super::super::emit::{Applied, Emitted, Locked, Rewriting, Taken};
use super::super::ingest::{Ingest, Tally};
use super::answers::{Answers, Moment, Search};
use super::reply::{Hook, Reply};
use crate::cli::failure::Failure;
use crate::cli::request::ignored::Ignored;
use crate::cli::request::persistence::Persistence;
use crate::cli::request::{Detail, Given, Kept, Line, Local, MessageRef, Named, Place, Queue, Spec};
use crate::cli::uttered::Uttered;
use crate::{HookEvent, Outcome};
use harness::{Halt, Harness, Output, Stopped, Task, Tasks};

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
    ground: &'ground Ground<'ground>,
}

#[derive(Next, Debug)]
enum Ingested<'ground> {
    Gathering(Gathering<'ground>),
    Ended(Ended<Result<Reply<'static>, Failure>>),
}

#[derive(Next, Debug)]
enum Gathered<'ground> {
    Aging(Boxed<Aging<'ground>>),
    Ended(Ended<Result<Reply<'static>, Failure>>),
}

#[derive(Debug)]
struct Stop<'ground> {
    ground: &'ground Ground<'ground>,
    local: Local,
    owners: Vec<Said>,
    said: Option<Body>,
    fresh: Vec<Body>,
    lines: Vec<Shown>,
}

#[derive(Edge, Debug)]
#[edge(on = Option<Answers>, to = Measured<'ground>, by = Measuring::measured)]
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
#[edge(on = Applied, to = Ended<Result<Uttered, Failure>>, by = Clearing::cleared)]
struct Clearing {
    saved: Result<(), Failure>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Continuing;

#[derive(serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(from = "Switch")]
struct Continuation(Option<Continuing>);

#[steps]
impl Settings {
    const HOOKS: &'static str = "hooks";
    const TEMPORARY: &'static str = "/private/tmp";
    const HARNESS: &'static str = "claude-";

    pub fn installed<A: Answerer>(ground: &Ground<'_>, tape: Tape<A>) -> Played<Result<Uttered, Failure>> {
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

    fn begun<'ground>(ground: &'ground Ground<'ground>, harness: Given) -> Locating<'ground> {
        Locating { local: Read(ground.kept(Kept::Local).file()), ground, harness }
    }

    #[asks(folder: Option<Make>, settings: Write)]
    fn saving(
        held: Option<Locked>,
        before: Option<Queue>,
        made: Option<Result<Written, Refusal>>,
        wrote: Result<Written, Refusal>,
    ) -> Rewriting<Clearing> {
        let saved = made.unwrap_or(Ok(Written)).and(wrote).map(|_saved| ()).map_err(Failure::Unsaved);
        let emitted = match (held, before.filter(|_queue| saved.is_ok())) {
            (Some(locked), Some(queue)) => locked.rewritten(&queue, &queue.clone().installed()),
            (locked, _queue) => Locked::released(locked),
        };
        emitted.applied(Clearing { saved })
    }
}

impl Clearing {
    fn cleared(self, applied: Applied) -> Ended<Result<Uttered, Failure>> {
        Ended(self.saved.and(applied.queued).map(|()| Uttered::silent(Ok(Outcome::Settings))))
    }
}

#[steps]
impl<'ground> Identified<'ground> {
    #[asks(local: Read)]
    fn locating(ground: &'ground Ground<'ground>, harness: Given, read: Result<Text, Refusal>) -> Reading<'ground> {
        let queued = Local::heard(read).queue.map(|file| ground.resolved(&file));
        let (lock, queue) =
            (queued.as_ref().map(|file| Lock(file.file())), queued.as_ref().map(|file| Read(file.file())));
        Reading { lock, queue, read: Read(ground.kept(Kept::Settings).file()), ground, harness, queued }
    }

    #[asks(lock: Option<Lock>, queue: Option<Read>, read: Read)]
    fn reading(
        ground: &'ground Ground<'ground>,
        harness: &Given,
        queued: Option<Place>,
        locked: Option<Result<Written, Refusal>>,
        unread: Option<Result<Text, Refusal>>,
        read: Result<Text, Refusal>,
    ) -> Saved {
        let file = ground.kept(Kept::Settings);
        let opened = queued.zip(locked.zip(unread)).map(|(place, (lock, queue))| Locked::held(place, lock, queue));
        let (held, before) =
            opened.map_or((None, Ok(None)), |Taken { locked: holding, queue }| (Some(holding), queue.map(Some)));
        let configured = match read {
            Ok(text) => Json::read(text.read()).map_err(Failure::Unsettled),
            Err(Refusal::Missing) => Ok(Fields::default()),
            Err(refused) => Err(Failure::Unsaved(refused)),
        };
        let rendered = before.and_then(|queue| {
            let fields = configured?;
            let listed = Settings::listed(HookEvent::VARIANTS, harness, fields.without(Settings::HOOKS));
            Ok((queue, Json::Pretty.written(&listed).map_err(Failure::Render)?))
        });
        match rendered {
            Ok((queue, written)) => {
                let folder = file.parent().map(|directory| Make(directory.file()));
                let settings = Write(file.file(), Text::new(format!("{written}\n")));
                Saved::Saving(Saving { folder, settings, held, before: queue })
            }
            Err(failure) => Saved::Rewriting(Locked::released(held).applied(Clearing { saved: Err(failure) })),
        }
    }

    #[asks(user: UserId)]
    fn identifying(
        ground: &'ground Ground<'ground>,
        answered: Result<Uid, Unanswered<Unidentified>>,
    ) -> Identified<'ground> {
        let user = answered.ignoring(Ignored::Unidentified).ok_or(Failure::Unidentified);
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
        ground: &'hook Ground<'hook>,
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

#[steps]
impl<'ground> Measuring<'ground> {
    #[asks(ended: Fetch<EndedTasks>, last: Option<Fetch<LastSaid>>, owners: Fetch<OwnerHistory>, local: Read, folders: Vec<List>)]
    fn gathering(
        stopping: &'ground Stopping,
        ground: &'ground Ground<'ground>,
        finished: Result<Vec<TaskId>, Refusal>,
        stored: Option<Result<Option<Body>, Refusal>>,
        history: Result<Vec<Said>, Refusal>,
        configured: Result<Text, Refusal>,
        listed: Vec<Result<Vec<File>, Refusal>>,
    ) -> Gathered<'ground> {
        match finished.map_err(Failure::Refused) {
            Ok(ended) => {
                let local = Local::heard(configured);
                let outputs = stopping.session.as_ref().map(|_session| Harness::outputs(listed));
                let last = stored.and_then(|read| read.ignoring(Ignored::Unanswered)).flatten();
                let owners = history.ignoring(Ignored::Unanswered).unwrap_or_default();
                let said = stopping.said.clone().or(last);
                let stop = Stop { ground, local, owners, said, fresh: Vec::new(), lines: Vec::new() };
                Gathered::Aging(Boxed::new(Aging {
                    ages: outputs.iter().flatten().map(Output::age).collect(),
                    outputs,
                    stopped: Stopped::from(ended),
                    stop,
                }))
            }
            Err(failure) => Gathered::Ended(Ended(Err(failure))),
        }
    }

    #[asks(ages: Vec<Age>)]
    fn aging(
        outputs: Option<Vec<Output>>,
        stopped: Stopped,
        stop: Stop<'ground>,
        aged: Vec<Result<Aged, Refusal>>,
    ) -> Tailing<'ground> {
        let fresh = outputs.map(|listed| {
            let kept = listed.into_iter().zip(aged).filter_map(|(output, age)| Task::fresh(age).map(|_fresh| output));
            kept.collect::<Vec<_>>()
        });
        Tailing {
            tails: fresh.iter().flatten().map(Output::tail).collect(),
            overruns: Fetch(Overruns),
            scratch: Make(stop.ground.kept(Kept::Agents).file()),
            outputs: fresh,
            stopped,
            stop,
        }
    }

    #[asks(tails: Vec<Tail>, overruns: Fetch<Overruns>, scratch: Make)]
    fn tailing(
        outputs: Option<Vec<Output>>,
        stopped: &Stopped,
        stop: Stop<'ground>,
        tails: Vec<Result<Tailed, Refusal>>,
        overran: Result<Vec<Body>, Refusal>,
        made: Result<Written, Refusal>,
    ) -> Search<Measuring<'ground>> {
        let reported = overran.ignoring(Ignored::Unanswered).unwrap_or_default();
        let tasks = outputs.map(|listed| {
            let read = listed.into_iter().zip(tails).filter_map(|(output, tail)| {
                let Tailed { bytes, aged } = tail.ignoring(Ignored::Untasked)?;
                Task::new(output, &bytes, aged)
            });
            read.collect::<Tasks>().unstopped(stopped)
        });
        let fresh: Vec<Body> =
            tasks.iter().flat_map(Tasks::hung).filter(|task| reported.contains(task).not()).cloned().collect();
        let halt = fresh.first().map_or_else(|| tasks.as_ref().map_or(Halt::Live, Halt::from), |_first| Halt::Overrun);
        let history = stop.owners.clone();
        let scratch = stop.ground.kept(Kept::Agents);
        let said = stop.said.clone();
        let measuring = Measuring { stop: Stop { fresh, ..stop }, halt };
        match (made, said) {
            (Err(refused), _said) => Search::Found(Measured::Ended(Ended(Err(Failure::Refused(refused))))),
            (Ok(_made), Some(last)) => Answers::searched(&scratch, &last, Moment::Stopping, &history, measuring),
            (Ok(_made), None) => Search::Found(measuring.take(None)),
        }
    }

    fn measured(self, answers: Option<Answers>) -> Measured<'ground> {
        let Measuring { stop: Stop { ground, local, owners, said, fresh, .. }, halt } = self;
        let lines = Stopping::lead(halt, &fresh).into_iter().chain(answers.map(Answers::shown)).collect();
        let queued = local.queue.as_ref().filter(|_queued| halt == Halt::Stalled).map(|file| ground.resolved(file));
        let stop = Stop { ground, local, owners, said, fresh, lines };
        match queued {
            Some(file) => Measured::Locking(Locking { lock: Lock(file.file()), read: Read(file.file()), stop, file }),
            None => Measured::Rewriting(stop.finished(None, Emitted::default())),
        }
    }

    #[asks(lock: Lock, read: Read)]
    fn locking(
        stop: Stop<'ground>,
        file: Place,
        locked: Result<Written, Refusal>,
        read: Result<Text, Refusal>,
    ) -> Measured<'ground> {
        let Taken { locked: held, queue: opened } = Locked::held(file, locked, read);
        let checkout = stop.local.checkout.as_ref().map(|checkout| stop.ground.resolved(checkout));
        match (opened, checkout) {
            (Ok(queue), Some(directory)) if queue.open().is_some() => Measured::Draining(Draining {
                listed: PullList { directory: directory.into_inner() },
                stop,
                held,
                queue,
            }),
            (Ok(queue), None) => Measured::Settling(stop.settling(held, queue, Vec::new())),
            (Err(unread), _) => {
                Measured::Rewriting(stop.finished(Some(Shown::said(unread)), Locked::released(Some(held))))
            }
            (Ok(_queue), Some(_directory)) => Measured::Rewriting(stop.finished(None, Locked::released(Some(held)))),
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
        emitted.committed(commits).applied(Finishing { lines: self.lines.into_iter().chain(shown).collect() })
    }
}

#[steps]
impl<'ground> Measuring<'ground> {
    #[asks(listed: PullList)]
    fn draining(
        stop: Stop<'ground>,
        held: Locked,
        queue: Queue,
        listed: Result<Vec<Listed>, Unanswered<JsonFailure>>,
    ) -> Settling<'ground> {
        stop.settling(held, queue, listed.ignoring(Ignored::Undrained).unwrap_or_default())
    }

    #[asks(stats: Vec<Stat>, specs: Vec<Read>)]
    fn settling(
        stop: Stop<'ground>,
        held: Locked,
        queue: &Queue,
        landed: &[Listed],
        kinds: Vec<Kind>,
        specs: Vec<Result<Text, Refusal>>,
    ) -> Rewriting<Finishing> {
        let gone: BTreeMap<Given, Kind> = queue.directories().into_iter().zip(kinds).collect();
        let drained = queue.clone().drained(landed, None, |given| gone.get(given).copied().unwrap_or(Kind::File));
        let read = specs.into_iter().filter_map(|text| text.ignoring(Ignored::Untitled));
        let typed = read.filter_map(|text| Toml::read::<Spec>(text.read()).ignoring(Ignored::Untitled));
        let naming = Naming { specs: typed.collect(), owners: &stop.owners };
        let next = drained.next(&naming.specs, landed);
        let shown = drained.open().map(|open| Queued { queue: open, landed, naming: &naming, next }.shown());
        stop.finished(shown, held.rewritten(queue, &drained))
    }
}

impl Finishing {
    fn finished(self, applied: Applied) -> Ended<Result<Reply<'static>, Failure>> {
        let Applied { queued, stored } = applied;
        let _rewritten = queued.ignoring(Ignored::Unrewritten);
        let _stored = stored.ignoring(Ignored::Unanswered);
        Ended(Ok(Stopping::decided(&self.lines)))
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

    fn shown(&self) -> Shown {
        let open = self.queue.listed(self.landed, self.naming);
        let items = open.iter().filter_map(|item| Json::Compact.written(item).ignoring(Ignored::Unencoded));
        let scheduled = self.next.iter().map(|next| Scheduled { next: next.clone(), title: self.naming.spec(next) });
        let next = scheduled.filter_map(|next| Json::Compact.written(&next).ignoring(Ignored::Unencoded));
        let lines = items.chain(next).fold(format!("{}\n", Queued::HEADER), |shown, line| format!("{shown}{line}\n"));
        Shown::said(lines)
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
