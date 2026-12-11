use console_ports::Shown;
use dispatch_ports::{Printed, Ran, Unanswered};
use file_ports::Text;
use gh_ports::{
    BranchPull, Check, CheckName, ChecksList, ChecksWatch, Compare, Compared, Head, JobLog, Opened, PullBody,
    PullCreate, PullHead, PullNumber, State as Bucket,
};
use grammar::Grammar;
use grammar::lines::Lines;
use grammar::report::MissedMutant;
use invariants::Ignoring;
use json_ports::JsonFailure;
use machine::{Boxed, Edge, Next, Read, Refusal, State};
use timer_ports::{Deadline, Due, Pause, Timeout, Wall};

use super::super::super::reconciling::{
    Attempted, Escalations, Followed, Installs, Ledger, Locking, Merges, Reconciled, Reconciles, Seat,
};
use super::super::cites::Cites;
use super::super::reply::Reply;
use super::boundary::{At, Branched, FailedJob, Pushed};
use super::desk::{Desk, Finished, Sent, Then, Unsettled};
use crate::Outcome;
use crate::cli::failure::Failure;
use crate::cli::request::ignored::Ignored;
use crate::cli::request::persistence::Persistence;
use crate::cli::request::{
    Cause as Escalation, Detail, Encoded, Job, Kept, Line, Origin, Queue, Sha, Target, UnreadStep,
};
use newtype::{Ours, Wrapping};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Verdict {
    Green,
    Red(Vec<FailedJob>),
}

#[derive(Debug)]
pub(super) struct Opening<'ground> {
    desk: Desk<'ground>,
    origin: Origin,
    branched: Branched,
}

#[derive(Debug)]
pub(super) struct Watched<'ground> {
    desk: Desk<'ground>,
    origin: Origin,
    pushed: Pushed,
    passed: Vec<Target>,
}

#[derive(Ours, serde::Serialize, Debug)]
struct Moved {
    head: Sha,
    followed: Followed,
}

#[derive(Ours, serde::Serialize, Debug)]
struct Logged {
    failed: PullNumber,
    head: Sha,
    jobs: Vec<Excerpt>,
}

#[derive(Ours, serde::Serialize, Debug)]
pub(super) struct Excerpt {
    check: CheckName,
    job: Job,
    lines: Vec<Line>,
}

#[derive(Edge, Debug)]
#[edge(on = Result<Reconciled, Failure>, to = Then<Polling<'ground>>, by = Awaiting::awaited)]
pub(super) struct Awaiting<'ground>(Watched<'ground>);

#[derive(Edge, Debug)]
#[edge(on = Result<Reconciled, Failure>, to = Concluded<'ground>, by = Judging::judged)]
pub(super) struct Judging<'ground> {
    watched: Watched<'ground>,
    verdict: Verdict,
}

#[derive(Next, Debug)]
pub(super) enum Polled<'ground> {
    Finished(Finished),
    Holding(Holding<'ground>),
}

#[derive(Next, Debug)]
pub(super) enum Held<'ground> {
    Finished(Finished),
    Judging(Boxed<Locking<Judging<'ground>>>),
    Watching(Watching<'ground>),
}

#[derive(Next, Debug)]
pub(super) enum Concluded<'ground> {
    Finished(Finished),
    Logging(Logging<'ground>),
}

impl<'ground> Citing<'ground> {
    pub(super) fn began(desk: Desk<'ground>, origin: Origin, branched: Branched) -> Citing<'ground> {
        let compare = branched.made(|_branch, head| Compare::Ahead {
            head,
            repository: origin.repository.clone(),
            directory: origin.checkout.inner().clone(),
        });
        Citing { compare, opening: Opening { desk, origin, branched } }
    }
}

impl<'ground> Awaiting<'ground> {
    fn awaited(self, reconciled: Result<Reconciled, Failure>) -> Then<Polling<'ground>> {
        let Awaiting(watched) = self;
        let pull = watched.pushed.made(|pull, _head| pull);
        let done = reconciled.ignoring(Ignored::Unreconciled);
        let refused = done.as_ref().and_then(|read| read.dispatch(pull)) == Some(Attempted::Refused);
        let escalated = done.as_ref().and_then(|read| read.escalation(pull)).is_some();
        let moved = done.and_then(|read| read.followed().into_iter().find(|follow| follow.is(pull).is_some()));
        match (refused, escalated, moved) {
            (true, _escalated, _moved) => Then::finished(watched.unread(UnreadStep::Dispatch)),
            (false, true, _moved) => Then::finished(Desk::finished(Ok(Reply::Pass(Outcome::Escalated)))),
            (false, false, Some(followed)) => {
                let head = Sha::new(watched.pushed.made(|_pull, head| head).to_string());
                let told = Moved { head, followed };
                let reason = Encoded::told(&Shown::said(Moved::TOLD), [&told]);
                Then::finished(Desk::finished(Ok(Reply::Block { reason })))
            }
            (false, false, None) => Then::Next(watched.polling()),
        }
    }
}

impl<'ground> Judging<'ground> {
    fn judged(self, reconciled: Result<Reconciled, Failure>) -> Concluded<'ground> {
        let Judging { watched, verdict } = self;
        let pull = watched.pushed.made(|pull, _head| pull);
        let done = reconciled.ignoring(Ignored::Unreconciled);
        match (done.as_ref().and_then(|read| read.escalation(pull)), verdict) {
            (Some(_raised), _verdict) => Concluded::Finished(Desk::finished(Ok(Reply::Pass(Outcome::Escalated)))),
            (None, Verdict::Green) => Concluded::Finished(watched.desk.cleared(&watched.passed)),
            (None, Verdict::Red(jobs)) => watched.logging(jobs, Vec::new()),
        }
    }
}

impl<'ground> Watched<'ground> {
    const WATCH: Timeout = Timeout::new(20 * 60);
    const POLL: Pause = Pause::new(10);
    const UNLOGGED: &'static str = "(the log could not be read)";

    pub(super) fn began(
        desk: Desk<'ground>,
        origin: Origin,
        pushed: Pushed,
        passed: Vec<Target>,
    ) -> Boxed<Locking<Awaiting<'ground>>> {
        let watched = Watched { desk, origin, pushed, passed };
        Boxed::new(watched.reconciled(Awaiting))
    }

    fn reconciled<K: Edge<Result<Reconciled, Failure>>>(self, then: impl FnOnce(Watched<'ground>) -> K) -> Locking<K>
    where
        K::Next: machine::Driven,
    {
        let ground = self.desk.ground;
        let seat = ground.made(|now| Seat { origin: self.origin.clone(), now, lock: ground.kept(Kept::Reconcile) });
        let from = self.desk.ground.rendered(&self.desk.directory);
        let escalations =
            self.desk.queue().map_or(Escalations::Withheld, |file| Escalations::Taken(Ledger { file, from }));
        let (merges, installs) = (Merges::Withheld, Installs::Withheld);
        Reconciles::begun(seat, Queue::default(), Persistence::File, merges, installs, escalations, then(self))
    }

    fn unread(&self, step: UnreadStep) -> Finished {
        self.desk.escalated(Some(&At::Pull(self.pushed)), Escalation::Unread(step))
    }

    fn listed(&self) -> ChecksList {
        ChecksList {
            pull: self.pushed.made(|pull, _head| pull),
            repository: self.origin.repository.clone(),
            directory: self.origin.checkout.inner().clone(),
        }
    }

    fn head(&self) -> PullHead {
        PullHead {
            pull: self.pushed.made(|pull, _head| pull),
            repository: self.origin.repository.clone(),
            directory: self.origin.checkout.inner().clone(),
        }
    }

    fn polling(self) -> Polling<'ground> {
        let deadline = Deadline::after(self.desk.start, Self::WATCH);
        Polling { checks: self.listed(), watched: self, deadline }
    }

    fn logging(self, jobs: Vec<FailedJob>, excerpts: Vec<Excerpt>) -> Concluded<'ground> {
        if let Some(job) = jobs.first().map(|failed| failed.made(|_check, job| job)) {
            let log = JobLog {
                job,
                repository: self.origin.repository.clone(),
                directory: self.origin.checkout.inner().clone(),
            };
            Concluded::Logging(Logging { log, jobs, excerpts, watched: self })
        } else {
            let logged = self.pushed.made(|pull, head| Logged {
                failed: pull,
                head: Sha::new(head.to_string()),
                jobs: excerpts,
            });
            let reason = Encoded::told(&Shown::said(Logged::TOLD), [&logged]);
            Concluded::Finished(Desk::finished(Ok(Reply::Block { reason })))
        }
    }
}

#[derive(State, Debug)]
#[state(Next = Then<Titling<'ground>>, by = Opening::citing)]
pub(super) struct Citing<'ground> {
    #[asks]
    compare: Compare,
    opening: Opening<'ground>,
}

#[derive(State, Debug)]
#[state(Next = Then<Creating<'ground>>, by = Opening::titling)]
pub(super) struct Titling<'ground> {
    #[asks]
    spec: Read,
    opening: Opening<'ground>,
    body: Cites,
    detail: Detail,
}

#[derive(State, Debug)]
#[state(Next = Then<Numbering<'ground>>, by = Opening::creating)]
pub(super) struct Creating<'ground> {
    #[asks]
    create: PullCreate,
    opening: Opening<'ground>,
}

#[derive(State, Debug)]
#[state(Next = Then<Boxed<Locking<Awaiting<'ground>>>>, by = Opening::numbering)]
pub(super) struct Numbering<'ground> {
    #[asks]
    pull: BranchPull,
    opening: Opening<'ground>,
}

#[derive(State, Debug)]
#[state(Next = Polled<'ground>, by = Opening::polling)]
pub(super) struct Polling<'ground> {
    #[asks]
    checks: ChecksList,
    watched: Watched<'ground>,
    deadline: Deadline,
}

#[derive(State, Debug)]
#[state(Next = Held<'ground>, by = Opening::holding)]
pub(super) struct Holding<'ground> {
    #[asks]
    head: PullHead,
    watched: Watched<'ground>,
    verdict: Option<Verdict>,
    deadline: Deadline,
}

#[derive(State, Debug)]
#[state(Next = Pausing<'ground>, by = Opening::watching)]
pub(super) struct Watching<'ground> {
    #[asks]
    watch: ChecksWatch,
    watched: Watched<'ground>,
    deadline: Deadline,
}

#[derive(State, Debug)]
#[state(Next = Then<Polling<'ground>>, by = Opening::pausing)]
pub(super) struct Pausing<'ground> {
    #[asks]
    pause: Pause,
    watched: Watched<'ground>,
    deadline: Deadline,
}

#[derive(State, Debug)]
#[state(Next = Concluded<'ground>, by = Opening::logging)]
pub(super) struct Logging<'ground> {
    #[asks]
    log: JobLog,
    jobs: Vec<FailedJob>,
    excerpts: Vec<Excerpt>,
    watched: Watched<'ground>,
}

impl<'ground> Opening<'ground> {
    fn unread(&self, step: UnreadStep) -> Finished {
        self.desk.escalated(Some(&At::Branch(self.branched.clone())), Escalation::Unread(step))
    }

    fn citing(state: Citing<'ground>, compared: Result<Compared, Unanswered<JsonFailure>>) -> Then<Titling<'ground>> {
        let Citing { opening, .. } = state;
        let cites = match compared.map(Compared::messages) {
            Ok(messages) => messages.first().map(|_first| Cites::read(&messages)).ok_or(UnreadStep::Commits),
            Err(_unread) => Err(UnreadStep::Commits),
        };
        let titling = cites.and_then(|read| {
            let specs = opening.desk.local.specs.as_ref().ok_or(UnreadStep::NoSpecs)?;
            let detail = read.first().ok_or(UnreadStep::Spec)?.clone();
            let named = detail.made(|project, _number| specs.spec(project));
            let spec = Read(opening.desk.ground.resolved(&named).file());
            Ok((spec, read, detail))
        });
        match titling {
            Ok((spec, body, detail)) => Then::Next(Titling { spec, opening, body, detail }),
            Err(step) => Then::finished(opening.unread(step)),
        }
    }

    fn titling(state: Titling<'ground>, read: Result<Text, Refusal>) -> Then<Creating<'ground>> {
        let Titling { opening, body, detail, .. } = state;
        let titled = read.ignoring(Ignored::Untitled).ok_or(UnreadStep::Spec).and_then(|spec| detail.titled(&spec));
        match titled {
            Ok(title) => {
                let create = PullCreate {
                    branch: opening.branched.made(|branch, _head| branch.clone()),
                    title: title.to_string(),
                    body: PullBody::generated(&body.line()).inner().clone(),
                    repository: opening.origin.repository.clone(),
                    directory: opening.origin.checkout.inner().clone(),
                };
                Then::Next(Creating { create, opening })
            }
            Err(step) => Then::finished(opening.unread(step)),
        }
    }

    fn creating(state: Creating<'ground>, created: Option<Ran>) -> Then<Numbering<'ground>> {
        let Creating { opening, .. } = state;
        match created.and_then(Ran::printed) {
            Some(_printed) => {
                let pull = BranchPull {
                    branch: opening.branched.made(|branch, _head| branch.clone()),
                    repository: opening.origin.repository.clone(),
                    directory: opening.origin.checkout.inner().clone(),
                };
                Then::Next(Numbering { pull, opening })
            }
            None => Then::finished(opening.unread(UnreadStep::Open)),
        }
    }

    fn numbering(
        state: Numbering<'ground>,
        answered: Result<Opened, Unanswered<JsonFailure>>,
    ) -> Then<Boxed<Locking<Awaiting<'ground>>>> {
        let Numbering { opening, .. } = state;
        match answered {
            Ok(opened) => {
                let Opening { desk, origin, branched } = opening;
                let pushed = branched.made(|_branch, head| Pushed::new(Opened::pull(opened), head));
                let passed = vec![Target::from(&pushed), Target::from(&branched)];
                Then::Next(Watched::began(desk, origin, pushed, passed))
            }
            Err(_unread) => Then::finished(opening.unread(UnreadStep::Open)),
        }
    }

    fn polling(state: Polling<'ground>, listed: Result<Vec<Check>, Unanswered<JsonFailure>>) -> Polled<'ground> {
        let Polling { watched, deadline, .. } = state;
        let read = listed.ignoring(Ignored::Unlisted).map_or(Ok(None), |checks| Verdict::read(&checks));
        match read {
            Ok(verdict) => {
                let head = watched.head();
                Polled::Holding(Holding { head, watched, verdict, deadline })
            }
            Err(step) => Polled::Finished(watched.unread(step)),
        }
    }

    fn holding(state: Holding<'ground>, viewed: Result<Head, Unanswered<JsonFailure>>) -> Held<'ground> {
        let Holding { watched, verdict, deadline, .. } = state;
        match (viewed.map(|head| head.made(|_branch, sha| sha)), verdict) {
            (Ok(held), Some(read)) if held == watched.pushed.made(|_pull, head| head) => {
                Held::Judging(Boxed::new(watched.reconciled(|judged| Judging { watched: judged, verdict: read })))
            }
            (Ok(held), None) if held == watched.pushed.made(|_pull, head| head) => {
                let watch = ChecksWatch {
                    pull: watched.pushed.made(|pull, _head| pull),
                    repository: watched.origin.repository.clone(),
                    directory: watched.origin.checkout.inner().clone(),
                };
                Held::Watching(Watching { watch, watched, deadline })
            }
            (Ok(moved), _verdict) => {
                Held::Finished(Sent::ended(&At::Pull(watched.pushed), Unsettled::Unheld(Some(moved))))
            }
            (Err(_unread), _verdict) => Held::Finished(watched.unread(UnreadStep::Head)),
        }
    }

    fn watching(state: Watching<'ground>, _ran: Option<Ran>) -> Pausing<'ground> {
        let Watching { watched, deadline, .. } = state;
        Pausing { pause: Watched::POLL, watched, deadline }
    }

    fn pausing(state: Pausing<'ground>, now: Wall) -> Then<Polling<'ground>> {
        let Pausing { watched, deadline, .. } = state;
        match deadline.due(now) {
            Due::Pending => Then::Next(Polling { checks: watched.listed(), watched, deadline }),
            Due::Passed => Then::finished(watched.unread(UnreadStep::Overdue)),
        }
    }

    fn logging(state: Logging<'ground>, ran: Option<Ran>) -> Concluded<'ground> {
        let Logging { jobs, excerpts, watched, .. } = state;
        let log = ran.and_then(Ran::printed).unwrap_or_else(|| Printed::new(Watched::UNLOGGED.to_owned()));
        let (current, rest) = jobs.split_first().map_or_default(|(failed, rest)| (Some(failed.clone()), rest.to_vec()));
        let excerpted = current.map(|failed| Excerpt::excerpted(&failed, &log));
        watched.logging(rest, excerpts.into_iter().chain(excerpted).collect())
    }
}

impl Verdict {
    const GATE: &'static str = "mutants";

    fn gate(checks: &[Check]) -> Option<&Check> {
        checks.iter().find(|check| check.made(|name| name.to_string() == Verdict::GATE))
    }

    fn read(checks: &[Check]) -> Result<Option<Verdict>, UnreadStep> {
        let failed = checks
            .iter()
            .filter(|check| check.state() == Bucket::Failed)
            .map(|check| check.job().map(|job| FailedJob::new(check.made(CheckName::clone), job)))
            .collect::<Option<Vec<FailedJob>>>()
            .ok_or(UnreadStep::Checks)?;
        let settled = Verdict::gate(checks).is_some() && checks.iter().all(|check| check.state() == Bucket::Passed);
        Ok(match failed.first() {
            Some(_first) => Some(Verdict::Red(failed)),
            None => settled.then_some(Verdict::Green),
        })
    }
}

impl Excerpt {
    const LINES: usize = 40;

    fn excerpted(failed: &FailedJob, log: &Printed) -> Excerpt {
        let whole: Vec<String> = Lines::from(log.read()).into_iter().collect();
        let missed: Vec<String> = whole.iter().filter(|line| MissedMutant::read(line).is_some()).cloned().collect();
        let skipped = whole.len().saturating_sub(Excerpt::LINES);
        let lines = if missed.is_empty() { whole.into_iter().skip(skipped).collect() } else { missed };
        Excerpt {
            check: failed.made(|check, _job| check.clone()),
            job: failed.made(|_check, job| Job::new(job.to_string())),
            lines: lines.into_iter().map(Line::new).collect(),
        }
    }
}

impl Moved {
    const TOLD: &'static str = "The pull request named in followed was behind main at head. When followed is updated, GitHub updated it \
         from main on the remote: pull its branch, then end with DONE #<pr> <full sha of the updated head>. When \
         followed is behind, GitHub could not update it: merge origin/main, resolve any conflicts keeping both sides' \
         behaviour, push, then end with DONE #<pr> <full sha of the pushed head>.";
}

impl Logged {
    const TOLD: &'static str = "CI failed on the pull request below. Fix these jobs, whose log lines follow each, \
         push, then end with DONE #<pr> <full sha>.";
}
