mod harness;

use std::collections::BTreeMap;
use std::fmt;
use std::ops::Not;
use std::path::Path;

use console_ports::Shown;
use design_messages::{EndedTasks, LastSaid, Overran, Overruns, OwnerHistory, Said};
use dispatch_ports::Unanswered;
use file_ports::{Bytes, Kind, Text};
use gh_ports::{Listed, PullList};
use grammar::lines::Lines;
use id_ports::{Uid, Unidentified, UserId};
use invariants::Ignoring;
use json_ports::{Fields, Json, JsonFailure, Switch};
use machine::Patch;
use machine::{
    Aged, Commit, Driven, Edge, Ended, Fetch, File, List, Make, Next, Played, Read, Refusal, Stat, State, Tail, Tape,
    Write, Written,
};
use newtype::{Enumerated, Newtype, Ours, Serialize, Wrapping};
use transcript_ports::{Body, SessionId, TaskId, Uuid};

use super::super::Ground;
use super::super::ingest::{Ingest, Tally};
use super::answers::{Answers, Moment, Search};
use super::emit::{Applied, Applying, Emitted};
use super::reply::{Hook, Reply};
use crate::cli::failure::Failure;
use crate::cli::request::ignored::Ignored;
use crate::cli::request::persistence::Persistence;
use crate::cli::request::{Detail, Given, Kept, Line, Local, MessageRef, Named, Place, Queue, QueuePatch};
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

type Ending = Ended<Result<Reply<'static>, Failure>>;

#[derive(Edge, Debug)]
#[edge(on = Result<Tally, Failure>, to = Ingested<'ground>, by = Opening::opened)]
struct Opening<'ground> {
    stopping: &'ground Stopping,
    ground: &'ground Ground<'ground>,
}

#[derive(Next, Debug)]
enum Ingested<'ground> {
    Gathering(Gathering<'ground>),
    Ended(Ending),
}

#[derive(State, Debug)]
#[state(to = Gathered<'ground>, by = Gathering::gathered)]
struct Gathering<'ground> {
    #[asks]
    asks: (Make, Fetch<EndedTasks>, Option<Fetch<LastSaid>>, Fetch<OwnerHistory>, Fetch<Overruns>, Read, Vec<List>),
    stopping: &'ground Stopping,
    ground: &'ground Ground<'ground>,
}

#[derive(Next, Debug)]
enum Gathered<'ground> {
    Tailing(Tailing<'ground>),
    Ended(Ending),
}

#[derive(State, Debug)]
#[state(to = Search<Measuring<'ground>>, by = Tailing::tailed)]
struct Tailing<'ground> {
    #[asks]
    asks: (Vec<Tail>, Option<Read>),
    outputs: Option<Vec<Output>>,
    stopped: Stopped,
    said: Option<Body>,
    reported: Vec<Body>,
    stop: Stop<'ground>,
}

#[derive(Debug)]
struct Stop<'ground> {
    ground: &'ground Ground<'ground>,
    local: Local,
    owners: Vec<Said>,
    queue: Option<Result<Queue, Failure>>,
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
    Draining(Draining<'ground>),
    Settling(Settling<'ground>),
    Applying(Applying<Finishing>),
}

#[derive(State, Debug)]
#[state(to = Settling<'ground>, by = Draining::drained)]
struct Draining<'ground> {
    #[asks]
    listed: PullList,
    stop: Stop<'ground>,
    file: Given,
    queue: Queue,
}

#[derive(State, Debug)]
#[state(to = Applying<Finishing>, by = Settling::settled)]
struct Settling<'ground> {
    #[asks]
    asks: (Vec<Stat>, Vec<Read>),
    stop: Stop<'ground>,
    file: Given,
    queue: Queue,
    landed: Vec<Listed>,
}

#[derive(Edge, Debug)]
#[edge(on = Applied, to = Ending, by = Finishing::finished)]
struct Finishing {
    lines: Vec<Shown>,
}

#[derive(Debug)]
struct Queued<'shown> {
    queue: &'shown Queue,
    landed: &'shown [Listed],
    naming: &'shown Naming<'shown>,
}

#[derive(Debug)]
struct Naming<'shown> {
    folder: Option<&'shown Given>,
    texts: BTreeMap<Given, Text>,
    owners: &'shown [Said],
}

#[derive(State, Debug)]
#[state(to = Identified<'ground>, by = Identifying::identified)]
struct Identifying<'ground> {
    #[asks]
    user: UserId,
    ground: &'ground Ground<'ground>,
}

#[derive(Next, Debug)]
enum Identified<'ground> {
    Reading(Reading<'ground>),
    Ended(Ended<Result<Uttered, Failure>>),
}

#[derive(State, Debug)]
#[state(to = Saved, by = Reading::read)]
struct Reading<'ground> {
    #[asks]
    read: Read,
    ground: &'ground Ground<'ground>,
    harness: Given,
}

#[derive(Next, Debug)]
enum Saved {
    Saving(Saving),
    Ended(Ended<Result<Uttered, Failure>>),
}

#[derive(State, Debug)]
#[state(to = Ended<Result<Uttered, Failure>>, by = Saving::saved)]
struct Saving {
    #[asks]
    asks: (Option<Make>, Write),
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

    pub fn installed(ground: &Ground<'_>, tape: Tape<'_>) -> Played<Result<Uttered, Failure>> {
        match ground.harness() {
            Some(configured) => Reading::begun(ground, ground.rendered(configured)).driven(tape),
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
}

impl<'ground> Reading<'ground> {
    fn begun(ground: &'ground Ground<'ground>, harness: Given) -> Reading<'ground> {
        Reading { read: Read(ground.kept(Kept::Settings).file()), ground, harness }
    }

    fn read(self, read: Result<Text, Refusal>) -> Saved {
        let file = self.ground.kept(Kept::Settings);
        let configured = match read {
            Ok(text) => Json::read(text.read()).map_err(Failure::Unsettled),
            Err(Refusal::Missing) => Ok(Fields::default()),
            Err(refused) => Err(Failure::Unsaved(refused)),
        };
        let settings = configured
            .map(|fields| Settings::listed(HookEvent::VARIANTS, &self.harness, fields.without(Settings::HOOKS)));
        match settings.and_then(|listed| Json::Pretty.written(&listed).map_err(Failure::Render)) {
            Ok(written) => {
                let made = file.parent().map(|directory| Make(directory.file()));
                Saved::Saving(Saving { asks: (made, Write(file.file(), Text::new(format!("{written}\n")))) })
            }
            Err(failure) => Saved::Ended(Ended(Err(failure))),
        }
    }
}

impl Saving {
    fn saved(
        self,
        (made, wrote): (Option<Result<Written, Refusal>>, Result<Written, Refusal>),
    ) -> Ended<Result<Uttered, Failure>> {
        let saved = made.unwrap_or(Ok(Written)).and(wrote).map_err(Failure::Unsaved);
        Ended(saved.map(|_saved| Uttered::silent(Ok(Outcome::Settings))))
    }
}

impl<'ground> Identifying<'ground> {
    fn identified(self, answered: Result<Uid, Unanswered<Unidentified>>) -> Identified<'ground> {
        let user = answered.ignoring(Ignored::Unidentified).ok_or(Failure::Unidentified);
        let harness =
            user.map(|named| Given::new(Path::new(Settings::TEMPORARY).join(format!("{}{named}", Settings::HARNESS))));
        match harness {
            Ok(path) => Identified::Reading(Reading::begun(self.ground, path)),
            Err(failure) => Identified::Ended(Ended(Err(failure))),
        }
    }
}

impl Hook for Stopping {
    fn answered<'hook>(
        &'hook self,
        ground: &'hook Ground<'hook>,
        tape: Tape<'_>,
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
                let asks = (
                    Make(ground.kept(Kept::Agents).file()),
                    Fetch(EndedTasks),
                    last,
                    Fetch(OwnerHistory),
                    Fetch(Overruns),
                    Read(ground.kept(Kept::Local).file()),
                    folders,
                );
                Ingested::Gathering(Gathering { asks, stopping, ground })
            }
        }
    }
}

type Reads = (
    Result<Written, Refusal>,
    Result<Vec<TaskId>, Refusal>,
    Option<Result<Option<Body>, Refusal>>,
    Result<Vec<Said>, Refusal>,
    Result<Vec<Body>, Refusal>,
    Result<Text, Refusal>,
    Vec<Result<Vec<File>, Refusal>>,
);

impl<'ground> Gathering<'ground> {
    fn gathered(self, (made, ended, last, owners, overruns, local, listed): Reads) -> Gathered<'ground> {
        let Gathering { stopping, ground, .. } = self;
        match made.and(ended).map_err(Failure::Refused) {
            Ok(ended) => {
                let local = Local::heard(local);
                let outputs = stopping.session.as_ref().map(|_session| Harness::outputs(listed));
                let queue = local.queue.as_ref().map(|file| Read(ground.resolved(file).file()));
                let said = stopping
                    .said
                    .clone()
                    .or_else(|| last.and_then(|read| read.ignoring(Ignored::Unanswered)).flatten());
                let owners = owners.ignoring(Ignored::Unanswered).unwrap_or_default();
                let stop = Stop { ground, local, owners, queue: None, fresh: Vec::new(), lines: Vec::new() };
                Gathered::Tailing(Tailing {
                    asks: (outputs.iter().flatten().map(Output::tail).collect(), queue),
                    outputs,
                    stopped: Stopped::from(ended),
                    said,
                    reported: overruns.ignoring(Ignored::Unanswered).unwrap_or_default(),
                    stop,
                })
            }
            Err(failure) => Gathered::Ended(Ended(Err(failure))),
        }
    }
}

impl<'ground> Tailing<'ground> {
    fn tailed(
        self,
        (tails, queue): (Vec<Result<(Bytes, Aged), Refusal>>, Option<Result<Text, Refusal>>),
    ) -> Search<Measuring<'ground>> {
        let Tailing { outputs, stopped, said, reported, stop, .. } = self;
        let tasks = outputs.map(|listed| {
            let read = listed.into_iter().zip(tails).filter_map(|(output, tail)| {
                let (bytes, aged) = tail.ignoring(Ignored::Untasked)?;
                Task::new(output, &bytes, aged)
            });
            read.collect::<Tasks>().unstopped(&stopped)
        });
        let fresh: Vec<Body> =
            tasks.iter().flat_map(Tasks::hung).filter(|task| reported.contains(task).not()).cloned().collect();
        let halt = fresh.first().map_or_else(|| tasks.as_ref().map_or(Halt::Live, Halt::from), |_first| Halt::Overrun);
        let history = stop.owners.clone();
        let scratch = stop.ground.kept(Kept::Agents);
        let measuring = Measuring { stop: Stop { queue: queue.map(Queue::heard), fresh, ..stop }, halt };
        match said {
            Some(said) => Answers::searched(&scratch, &said, Moment::Stopping, history, measuring),
            None => Search::Found(measuring.take(None)),
        }
    }
}

impl<'ground> Measuring<'ground> {
    fn measured(self, answers: Option<Answers>) -> Measured<'ground> {
        let Measuring { stop: Stop { ground, local, owners, queue, fresh, .. }, halt } = self;
        let lines = Stopping::lead(halt, &fresh).into_iter().chain(answers.as_ref().map(Shown::said)).collect();
        let checkout = local.checkout.as_ref().map(|checkout| ground.resolved(checkout));
        let queued = local.queue.clone().zip(queue).filter(|_queued| halt == Halt::Stalled);
        let stop = Stop { ground, local, owners, queue: None, fresh, lines };
        match (queued, checkout) {
            (Some((file, Ok(queue))), Some(directory)) if queue.open().is_some() => Measured::Draining(Draining {
                listed: PullList { directory: directory.into_inner() },
                stop,
                file,
                queue,
            }),
            (Some((file, Ok(queue))), None) => Measured::Settling(stop.settling(file, queue, Vec::new())),
            (Some((_file, Err(unread))), _) => Measured::Applying(stop.finished(Some(Shown::said(unread)), None)),
            (Some((_, Ok(_))), Some(_)) | (None, _) => Measured::Applying(stop.finished(None, None)),
        }
    }
}

impl<'ground> Stop<'ground> {
    fn settling(self, file: Given, queue: Queue, landed: Vec<Listed>) -> Settling<'ground> {
        let stats = queue.directories().iter().map(|directory| Stat(self.ground.resolved(directory).file())).collect();
        let specs = self.specs(&queue).iter().map(|spec| Read(self.ground.resolved(spec).file())).collect();
        Settling { asks: (stats, specs), stop: self, file, queue, landed }
    }

    fn specs(&self, queue: &Queue) -> Vec<Given> {
        self.local.specs.as_ref().map_or_default(|folder| queue.specs(folder))
    }

    fn finished(self, shown: Option<Shown>, queue: Option<(Place, QueuePatch)>) -> Applying<Finishing> {
        let commits = vec![Commit::of(Overran::from(self.fresh))];
        Emitted::new(queue, commits).applied(Finishing { lines: self.lines.into_iter().chain(shown).collect() })
    }
}

impl<'ground> Draining<'ground> {
    fn drained(self, listed: Result<Vec<Listed>, Unanswered<JsonFailure>>) -> Settling<'ground> {
        let landed = listed.ignoring(Ignored::Undrained).unwrap_or_default();
        self.stop.settling(self.file, self.queue, landed)
    }
}

impl Settling<'_> {
    fn settled(self, (kinds, specs): (Vec<Kind>, Vec<Result<Text, Refusal>>)) -> Applying<Finishing> {
        let Settling { stop, file, queue, landed, .. } = self;
        let gone: BTreeMap<Given, Kind> = queue.directories().into_iter().zip(kinds).collect();
        let drained = queue.clone().drained(&landed, |given| gone.get(given).copied().unwrap_or(Kind::File));
        let read = stop.specs(&queue).into_iter().zip(specs);
        let texts = read.filter_map(|(spec, text)| Some((spec, text.ignoring(Ignored::Untitled)?))).collect();
        let naming = Naming { folder: stop.local.specs.as_ref(), texts, owners: &stop.owners };
        let shown = drained.open().map(|open| Shown::said(Queued { queue: open, landed: &landed, naming: &naming }));
        let patch = Queue::between(&queue, &drained);
        let place = stop.ground.resolved(&file);
        stop.finished(shown, Some((place, patch)))
    }
}

impl Finishing {
    fn finished(self, applied: Applied) -> Ending {
        let Applied { queued, stored } = applied;
        let _rewritten = queued.ignoring(Ignored::Unrewritten);
        let _stored = stored.ignoring(Ignored::Unanswered);
        Ended(Ok(Stopping::decided(&self.lines)))
    }
}

impl Named for Naming<'_> {
    fn spec(&self, cited: &Detail) -> Option<Line> {
        let text = self.texts.get(&self.folder?.spec(cited.project()))?;
        cited.titled(text).map(|heading| Line::new(heading.to_string()))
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
    const HEADER: &'static str = "Open items in the queue:";
}

impl fmt::Display for Queued<'_> {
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
