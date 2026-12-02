mod boundary;
mod hub;

use std::fmt;

use design_messages::{AgentId, FailedBefore, Failing, Reported};
use dispatch_ports::Ran;
use file_ports::Files;
use gh_ports::{CheckName, CommitSha};
use git_ports::{Branch, Changes, Listing, MergeHead, StatusShort, WorktreeList};
use grammar::Grammar;
use grammar::lines::Lines;
use grammar::report::MissedMutant;
use invariants::Ignoring;
use store_ports::Store;
use timer_ports::Timeout;

use super::super::Ground;
use super::super::crew::{Asked, Cut, Tape};
use super::release::Checkout;
use super::reply::{Hook, Reply};
use crate::cli::failure::Failure;
pub(crate) use crate::cli::request::UnreadStep;
use crate::cli::request::ignored::Ignored;
use crate::cli::request::{BranchName, Cause as Escalation, Given, Line, Local, Place, Target, Title};
use crate::{HookEvent, Outcome};
pub use boundary::Finishing;
use boundary::{At, Branched, FailedJob, Pushed, Reminder, Report, Said};
use console_ports::Shown;
use dispatch_ports::Printed;
use gh_ports::Merge;
pub use hub::Hub;
use hub::{Tip, Verdict};
use newtype::Wrapping;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ending {
    Stop,
    MergeMain { lacking: Vec<Title> },
    Failing(Vec<FailedJob>),
    Escalate(Escalation),
    Moved(CommitSha),
}

#[derive(Debug)]
struct Checked {
    ending: Ending,
    failing: Option<Failing>,
}

#[derive(Debug)]
struct Untyped;

#[derive(Debug)]
enum Unsettled {
    Unheld(Option<CommitSha>),
    Merging(Given),
    Dirty(Given, Changes),
    Unpushed(Given, Option<CommitSha>),
}

#[derive(Debug)]
struct Sent<'report> {
    at: &'report At,
    unsettled: Unsettled,
}

#[derive(Debug)]
struct Stalled {
    pushed: Pushed,
    lacking: Vec<Title>,
}

#[derive(Debug)]
struct Desk<'ground, 'run, F: Files, S: Store> {
    ground: &'ground Ground<'run, F, S>,
    local: &'ground Local,
    directory: &'ground Place,
    agent: Option<&'ground AgentId>,
}

#[derive(Debug)]
struct Logged {
    pushed: Pushed,
    jobs: Vec<Excerpt>,
}

#[derive(Debug)]
struct Excerpt {
    failed: FailedJob,
    lines: Vec<Line>,
}

impl Hook for Finishing {
    fn answered<F: Files + Clone, S: Store>(
        &self,
        ground: &Ground<'_, F, S>,
        tape: &Tape<'_>,
    ) -> Result<Reply<'_>, Failure> {
        let local = ground.local();
        let directory = ground.resolved(self.directory());
        let desk = Desk { ground, local: &local, directory: &directory, agent: self.agent() };
        let resolved = local.checkout.as_ref().map(|checkout| ground.resolved(checkout));
        match (self.said(), self.reminder(), resolved) {
            (Said::Typed(report), _reminder, Some(checkout)) => desk.reported(report, &checkout, tape),
            (Said::Typed(Report::Blocked(at, blocker)), _reminder, None) => {
                desk.escalated(Some(at), Escalation::Blocker(blocker.clone()))
            }
            (Said::Typed(Report::Done(at)), _reminder, None) => {
                desk.escalated(Some(at), Escalation::Unread(UnreadStep::NoCheckout))
            }
            (Said::Untyped, Reminder::First, _checkout) => Ok(Reply::Block { reason: Shown::said(Untyped) }),
            (Said::Untyped, Reminder::Repeated, _checkout) => {
                desk.escalated(None, Escalation::Unread(UnreadStep::Ending))
            }
        }
    }
}

impl<F: Files, S: Store> Desk<'_, '_, F, S> {
    const QUICK: Timeout = Timeout::new(60);

    fn reported(&self, report: &Report, checkout: &Place, tape: &Tape<'_>) -> Result<Reply<'static>, Failure> {
        let at = report.at();
        let hub = Hub::new(checkout);
        match Cut::settled(self.settled(at, hub, checkout, tape))? {
            Ok(Err(unsettled)) => Ok(Reply::Block { reason: Shown::said(Sent { at, unsettled }) }),
            Ok(Ok(tip)) => match report {
                Report::Blocked(_at, blocker) => self.escalated(Some(at), Escalation::Blocker(blocker.clone())),
                Report::Done(_at) => self.landed(at, tip.branch(), hub, tape),
            },
            Err(step) => self.escalated(Some(at), Escalation::Unread(step)),
        }
    }

    fn settled(
        &self,
        at: &At,
        hub: Hub<'_>,
        checkout: &Place,
        tape: &Tape<'_>,
    ) -> Result<Result<Tip, Unsettled>, Cut<UnreadStep>> {
        let tip = hub.tip(tape, at)?;
        match tip.head().filter(|held| *held == at.head()) {
            Some(head) => {
                let answered = tape.spoke(&WorktreeList, checkout, Self::QUICK)?;
                let listing = answered.map_err(|_unrun| Cut::Failed(UnreadStep::Worktrees))?;
                let listed = Listing::worktrees(&listing);
                let found = listed
                    .listed()
                    .iter()
                    .map(|worktree| Checkout::new(worktree, self.ground))
                    .find_map(|worktree| worktree.on(tip.branch()));
                match found {
                    Some(worktree) => self.kept(&worktree, tip, head, tape),
                    None => Ok(Ok(tip)),
                }
            }
            None => Ok(Err(Unsettled::Unheld(tip.head()))),
        }
    }

    fn kept(
        &self,
        worktree: &Checkout,
        tip: Tip,
        head: CommitSha,
        tape: &Tape<'_>,
    ) -> Result<Result<Tip, Unsettled>, Cut<UnreadStep>> {
        let shown = self.ground.rendered(worktree.place());
        let merging = tape.spoke(&MergeHead, worktree.place(), Self::QUICK)?;
        if merging.as_ref().and_then(Ran::succeeded).is_some() {
            Ok(Err(Unsettled::Merging(shown)))
        } else {
            let status = tape.spoke(&StatusShort, worktree.place(), Self::QUICK)?;
            let read = status.map_err(|_unrun| Cut::Failed(UnreadStep::Status))?;
            Ok(match Changes::dirty(read) {
                Some(dirty) => Err(Unsettled::Dirty(shown, dirty)),
                None if worktree.head() == Some(head) => Ok(tip),
                None => Err(Unsettled::Unpushed(shown, worktree.head())),
            })
        }
    }

    fn landed(&self, at: &At, branch: &Branch, hub: Hub<'_>, tape: &Tape<'_>) -> Result<Reply<'static>, Failure> {
        match at {
            At::Pull(pushed) => self.done(*pushed, branch, &[Target::from(pushed)], hub, tape),
            At::Branch(branched) => match Cut::settled(self.opened(branched, hub, tape))? {
                Ok(pushed) => self.done(pushed, branch, &[Target::from(&pushed), Target::from(branched)], hub, tape),
                Err(step) => self.escalated(Some(at), Escalation::Unread(step)),
            },
        }
    }

    fn opened(&self, branched: &Branched, hub: Hub<'_>, tape: &Tape<'_>) -> Result<Pushed, Cut<UnreadStep>> {
        let cites = hub.cited(tape, branched)?;
        let specs = self.local.specs.as_ref().ok_or(Cut::Failed(UnreadStep::NoSpecs))?;
        let spec = cites.first().ok_or(Cut::Failed(UnreadStep::Spec))?;
        let title = self.ground.titled(specs, spec).ok_or(Cut::Failed(UnreadStep::Detail))?;
        hub.opened(tape, branched, &cites, &Title::new(title.to_string()))
    }

    fn done(
        &self,
        pushed: Pushed,
        branch: &Branch,
        passed: &[Target],
        hub: Hub<'_>,
        tape: &Tape<'_>,
    ) -> Result<Reply<'static>, Failure> {
        let store = self.ground.store();
        let failed = store.read(FailedBefore::new(pushed.pull(), pushed.head())).ignoring(Ignored::Unremembered);
        let before = failed.unwrap_or_default();
        match Cut::settled(pushed.checked(tape, hub, branch, &before))? {
            Ok(Checked { ending, failing }) => {
                let reply = self.ended(pushed, passed, hub, tape, ending)?;
                failing.map(|recorded| store.write(recorded).ignoring(Ignored::Unremembered));
                Ok(reply)
            }
            Err(step) => self.escalated(Some(&At::Pull(pushed)), Escalation::Unread(step)),
        }
    }

    fn ended(
        &self,
        pushed: Pushed,
        passed: &[Target],
        hub: Hub<'_>,
        tape: &Tape<'_>,
        ending: Ending,
    ) -> Result<Reply<'static>, Failure> {
        match ending {
            Ending::Stop => {
                let reported = self.agent.map(|agent| Reported::new(pushed.pull(), agent.clone()));
                reported.map(|record| self.ground.store().write(record).ignoring(Ignored::Unreported));
                self.cleared(passed)
            }
            Ending::MergeMain { lacking } => Ok(Reply::Block { reason: Shown::said(Stalled { pushed, lacking }) }),
            Ending::Failing(jobs) => {
                Ok(Reply::Block { reason: Shown::said(Logged::fetched(tape, pushed, &jobs, hub)?) })
            }
            Ending::Escalate(escalation) => self.escalated(Some(&At::Pull(pushed)), escalation),
            Ending::Moved(held) => {
                let sent = Sent { at: &At::Pull(pushed), unsettled: Unsettled::Unheld(Some(held)) };
                Ok(Reply::Block { reason: Shown::said(sent) })
            }
        }
    }

    fn cleared(&self, passed: &[Target]) -> Result<Reply<'static>, Failure> {
        let queued =
            self.local.queue.as_ref().map(|file| self.ground.queue(file).map(|queue| (file, queue))).transpose()?;
        queued
            .and_then(|(file, queue)| {
                let cleared = queue.clone().cleared(passed);
                (cleared != queue).then(|| self.ground.queued(file, &cleared))
            })
            .transpose()?;
        Ok(Reply::Pass(Outcome::Hooked(HookEvent::SubagentStop)))
    }

    fn escalated(&self, at: Option<&At>, escalation: Escalation) -> Result<Reply<'static>, Failure> {
        let file = self.local.queue.as_ref().ok_or(Failure::Unplaced)?;
        let from = self.ground.rendered(self.directory);
        let queue = self.ground.queue(file)?.escalated(at.map(Target::from), escalation, &from);
        self.ground.queued(file, &queue)?;
        Ok(Reply::Pass(Outcome::Escalated))
    }
}

impl Pushed {
    fn checked(
        self,
        tape: &Tape<'_>,
        hub: Hub<'_>,
        branch: &Branch,
        before: &[CheckName],
    ) -> Result<Checked, Cut<UnreadStep>> {
        match hub.mergeable(tape, self.pull())? {
            Merge::Stale => Ok(Checked::ended(Ending::MergeMain { lacking: hub.lacking(tape, self.head())? })),
            Merge::Current => {
                hub.requested(tape, self, branch)?;
                let verdict = hub.settled(tape, self.pull())?;
                match Some(hub.held(tape, self.pull())?).filter(|held| *held != self.head()) {
                    Some(moved) => Ok(Checked::ended(Ending::Moved(moved))),
                    None => self.passed(tape, hub, verdict, before),
                }
            }
        }
    }

    fn passed(
        self,
        tape: &Tape<'_>,
        hub: Hub<'_>,
        verdict: Verdict,
        before: &[CheckName],
    ) -> Result<Checked, Cut<UnreadStep>> {
        let judged = self.judged(verdict, before);
        match judged.ending {
            Ending::Stop => Ok(Checked {
                ending: hub
                    .gated(tape, self.head())?
                    .map_or(Ending::Stop, |check| Ending::Escalate(Escalation::GatedRerun(check))),
                failing: judged.failing,
            }),
            Ending::MergeMain { .. } | Ending::Failing(_) | Ending::Escalate(_) | Ending::Moved(_) => Ok(judged),
        }
    }

    fn judged(self, verdict: Verdict, before: &[CheckName]) -> Checked {
        let jobs = verdict.failed();
        let names = jobs.iter().map(|job| job.check().clone()).collect();
        let failing = Some(Failing::new(self.pull(), self.head(), names));
        let repeated = jobs.iter().find(|job| before.contains(job.check()));
        let ending = match (repeated, jobs.first()) {
            (Some(job), _first) => Ending::Escalate(Escalation::RepeatFailure(job.check().clone())),
            (None, Some(_first)) => Ending::Failing(jobs),
            (None, None) => Ending::Stop,
        };
        Checked { ending, failing }
    }
}

impl Checked {
    fn ended(ending: Ending) -> Checked {
        Checked { ending, failing: None }
    }
}

impl Logged {
    const LINES: usize = 40;

    fn fetched(tape: &Tape<'_>, pushed: Pushed, failed: &[FailedJob], hub: Hub<'_>) -> Result<Logged, Asked> {
        let logged = failed.iter().map(|job| Ok(Excerpt::excerpted(job.clone(), &hub.log(tape, job.job())?)));
        Ok(Logged { pushed, jobs: logged.collect::<Result<_, Asked>>()? })
    }
}

impl Excerpt {
    fn excerpted(failed: FailedJob, log: &Printed) -> Excerpt {
        let whole: Vec<String> = Lines::from(log.read()).into_iter().collect();
        let missed: Vec<String> = whole.iter().filter(|line| MissedMutant::read(line).is_some()).cloned().collect();
        let skipped = whole.len().saturating_sub(Logged::LINES);
        let lines = if missed.is_empty() { whole.into_iter().skip(skipped).collect() } else { missed };
        Excerpt { failed, lines: lines.into_iter().map(Line::new).collect() }
    }
}

impl From<&Pushed> for Target {
    fn from(pushed: &Pushed) -> Target {
        Target::Pull(pushed.pull())
    }
}

impl From<&Branched> for Target {
    fn from(branched: &Branched) -> Target {
        Target::Branch(BranchName::new(branched.branch().to_string()))
    }
}

impl From<&At> for Target {
    fn from(at: &At) -> Target {
        match at {
            At::Pull(pushed) => Target::from(pushed),
            At::Branch(branched) => Target::from(branched),
        }
    }
}

impl fmt::Display for Untyped {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(
            "End your turn with exactly one line and nothing else: DONE <branch> <full sha> once that commit is the \
             pushed head of a branch with no pull request yet, DONE #<pr> <full sha> once the pull request's head is \
             that commit, or BLOCKED #<pr> <full sha> <cause> when you cannot go on. The cause is one of: design \
             <path::to::function> when that function cannot change without a design call, question <project#Dn> \
             when the transcript, once searched, holds no ruling that detail needs, or ci when CI infrastructure \
             fails. Anything else is not a block: go on with the work.",
        )
    }
}

impl fmt::Display for Stalled {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let pull = self.pushed.pull();
        write!(
            formatter,
            "Pull request #{pull} at {} is behind main or conflicts with it, so its CI cannot land it. Merge \
             origin/main, resolve any conflicts keeping both sides' behaviour, push, then end with DONE #{pull} <full \
             sha of the pushed head>.",
            self.pushed.head()
        )?;
        self.lacking.first().map_or(Ok(()), |_first| {
            write!(formatter, "\nMain has these merges the head lacks:")?;
            self.lacking.iter().try_for_each(|title| write!(formatter, "\n- {title}"))
        })
    }
}

impl fmt::Display for Sent<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Sent { at, unsettled } = self;
        let named = match at {
            At::Pull(pushed) => format!("Pull request #{}", pushed.pull()),
            At::Branch(branched) => format!("Branch {}", branched.branch()),
        };
        let reported = at.head();
        match unsettled {
            Unsettled::Unheld(Some(held)) => {
                write!(formatter, "{named} has head {held} on the remote, not {reported}.")
            }
            Unsettled::Unheld(None) => write!(formatter, "{named} is not on the remote."),
            Unsettled::Merging(worktree) => {
                let shown = worktree.inner().display();
                write!(formatter, "Worktree {shown} is in an unfinished merge; finish it and commit.")
            }
            Unsettled::Dirty(worktree, _changed) => write!(
                formatter,
                "Worktree {} has uncommitted changes; commit them, or delete what should not be kept.",
                worktree.inner().display()
            ),
            Unsettled::Unpushed(worktree, Some(held)) => {
                write!(formatter, "Worktree {} is at {held}, not {reported}.", worktree.inner().display())
            }
            Unsettled::Unpushed(worktree, None) => {
                write!(formatter, "Worktree {} holds no commit, not {reported}.", worktree.inner().display())
            }
        }?;
        write!(formatter, " Push, then end with the same line naming the full sha of the pushed head.")?;
        match unsettled {
            Unsettled::Dirty(_worktree, changed) => {
                changed.lines().iter().try_for_each(|line| write!(formatter, "\n{line}"))
            }
            Unsettled::Unheld(_) | Unsettled::Merging(_) | Unsettled::Unpushed(..) => Ok(()),
        }
    }
}

impl fmt::Display for Logged {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let pull = self.pushed.pull();
        writeln!(
            formatter,
            "CI failed on #{pull} at {}. Fix these jobs, push, then end with DONE #{pull} <full sha>.",
            self.pushed.head()
        )?;
        self.jobs.iter().try_for_each(|Excerpt { failed, lines }| {
            write!(formatter, "\n{} (job {}):\n", failed.check(), failed.job())?;
            lines.iter().try_for_each(|line| writeln!(formatter, "{line}"))
        })
    }
}
