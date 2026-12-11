use std::num::{NonZeroU32, NonZeroU64};
use std::process::ExitCode;
use std::time::Duration;

use design_ports::Versioned;
use dispatch_ports::Pid;
use file_ports::Location;
use gh_ports::{CommitSha, PullNumber, Repository, RunId, RunStatus as Status, Workflow};
use git_ports::Branch;
use grammar::Grammar;
use reconcile::{
    Attempt, Cause, Checkout, Decision, Dispatch, Landed, Merge, Mergeable, Observed, Plan, Pull, Queued, Raised,
    Removal, Restart, Run, Session, Working,
};
use test_failure::{Drawn, Failed, Passed};
use timer_ports::Elapsed;
use variant_ports::Enumerated;

#[derive(strum::VariantArray, Clone, Copy, Debug, PartialEq, Eq)]
enum Lane {
    One,
    Two,
}

#[derive(strum::VariantArray, Clone, Copy, Debug, PartialEq, Eq)]
enum Head {
    Old,
    New,
    Other,
}

#[derive(Clone, Copy, Debug)]
struct Opening {
    head: Head,
    merge: Mergeable,
}

#[derive(Clone, Copy, Debug)]
struct Ran {
    lane: Lane,
    head: Head,
    workflow: Workflow,
    attempt: Attempt,
    status: Status,
    since: Elapsed,
}

#[derive(Debug)]
struct Plans;

#[derive(Debug)]
struct Lanes<T> {
    one: T,
    two: T,
}

#[derive(Debug)]
struct Fixtures {
    heads: [CommitSha; 3],
    main: CommitSha,
    moved: CommitSha,
    updated: Lanes<CommitSha>,
    merged: Lanes<CommitSha>,
    branches: Lanes<Branch>,
}

impl<T> Lanes<T> {
    fn at(&self, lane: Lane) -> &T {
        match lane {
            Lane::One => &self.one,
            Lane::Two => &self.two,
        }
    }
}

impl Lane {
    fn number(self) -> PullNumber {
        PullNumber::new(match self {
            Lane::One => NonZeroU32::MIN,
            Lane::Two => NonZeroU32::MIN.saturating_add(1),
        })
    }

    fn of(pull: PullNumber) -> Option<Lane> {
        Lane::VARIANTS.iter().copied().find(|lane| lane.number() == pull)
    }
}

impl Ran {
    fn first(head: Head, workflow: Workflow, status: Status) -> Ran {
        Ran {
            lane: Lane::One,
            head,
            workflow,
            attempt: Attempt::new(NonZeroU32::MIN),
            status,
            since: Elapsed::default(),
        }
    }

    fn aged(self, since: Elapsed) -> Ran {
        Ran { since, ..self }
    }

    fn rerun(self) -> Ran {
        Ran { attempt: Attempt::new(NonZeroU32::MIN.saturating_add(1)), ..self }
    }
}

impl Fixtures {
    fn new() -> Result<Fixtures, Failed> {
        let sha = |spelled: String| -> Result<CommitSha, Failed> { Ok(spelled.parse::<CommitSha>()?) };
        let marked = |mark: char| -> Result<Lanes<CommitSha>, Failed> {
            Ok(Lanes { one: sha(format!("{mark}{:039x}", 1_u8))?, two: sha(format!("{mark}{:039x}", 2_u8))? })
        };
        let branch = |named: &str| Branch::try_from(named.to_owned());
        Ok(Fixtures {
            heads: [sha(format!("d{:039x}", 1_u8))?, sha(format!("d{:039x}", 2_u8))?, sha(format!("d{:039x}", 3_u8))?],
            main: sha(format!("a{:039x}", 1_u8))?,
            moved: sha(format!("a{:039x}", 2_u8))?,
            updated: marked('b')?,
            merged: marked('c')?,
            branches: Lanes { one: branch("graph/one")?, two: branch("graph/two")? },
        })
    }

    fn head(&self, head: Head) -> CommitSha {
        let [old, new, other] = self.heads;
        match head {
            Head::Old => old,
            Head::New => new,
            Head::Other => other,
        }
    }

    fn pull(&self, lane: Lane, opening: Opening) -> Pull {
        let branch = self.branches.at(lane).clone();
        Pull { number: lane.number(), branch, head: self.head(opening.head), merge: opening.merge }
    }

    fn observed(&self, openings: &[Opening], ran: &[Ran]) -> Observed {
        let pulls = Lane::VARIANTS.iter().zip(openings).map(|(lane, opening)| self.pull(*lane, *opening));
        let ids = (1..).filter_map(NonZeroU64::new).map(RunId::new);
        let runs = ids.zip(ran).map(|(id, seeded)| Run {
            id,
            branch: self.branches.at(seeded.lane).clone(),
            head: self.head(seeded.head),
            workflow: seeded.workflow,
            attempt: seeded.attempt,
            status: seeded.status,
            since: seeded.since,
        });
        Observed {
            pulls: pulls.collect(),
            runs: runs.collect(),
            escalated: Vec::new(),
            queued: Queued::Empty,
            held: Vec::new(),
            main: Some(self.main),
            installed: Versioned::read(&self.main.to_string()),
            landed: Vec::new(),
            checkouts: Vec::new(),
            work: None,
        }
    }

    fn landed(&self, lane: Lane, head: Head) -> Landed {
        Landed { number: lane.number(), branch: self.branches.at(lane).clone(), head: self.head(head), merged: None }
    }

    fn checkout(&self, lane: Lane, head: Head) -> Checkout {
        let path = Location::from(format!("wt-{lane:?}-{head:?}"));
        Checkout { path, branch: self.branches.at(lane).clone(), head: self.head(head) }
    }

    fn removal(&self, lane: Lane, head: Head) -> Removal {
        let Checkout { path, branch, .. } = self.checkout(lane, head);
        Removal { pull: lane.number(), checkout: path, branch }
    }

    fn applied(&self, observed: Observed, plan: &Plan) -> Observed {
        let Observed { pulls, runs, escalated, held, main, installed, landed, checkouts, work, queued } = observed;
        let ids = (1..).filter_map(NonZeroU64::new).map(RunId::new).skip(runs.len());
        let started = plan.dispatches.iter().zip(ids).filter_map(|(Dispatch { pull, branch }, id)| {
            let head = pulls.iter().find(|open| open.number == *pull).map(|open| open.head)?;
            let (attempt, since) = (Attempt::new(NonZeroU32::MIN), Elapsed::default());
            let workflow = Workflow::Mutants;
            Some(Run { id, branch: branch.clone(), head, workflow, attempt, status: Status::Active, since })
        });
        let cancelled =
            |run: Run| if plan.cancels.contains(&run.id) { Run { status: Status::Cancelled, ..run } } else { run };
        let ran: Vec<Run> = runs.into_iter().chain(started).map(cancelled).collect();
        let moved = |open: Pull| {
            let updated =
                plan.updates.iter().filter(|updated| **updated == open.number).find_map(|updated| Lane::of(*updated));
            match updated.map(|lane| *self.updated.at(lane)) {
                Some(head) => Pull { head, merge: Mergeable::Clean, ..open },
                None => open,
            }
        };
        let current: Vec<Pull> = pulls.into_iter().map(moved).collect();
        let lands = plan.merges.iter().flat_map(|Merge { pull, head }| {
            let landing = current.iter().filter(move |open| open.number == *pull);
            let merged = Some(Elapsed::default());
            landing.map(move |open| Landed { number: open.number, branch: open.branch.clone(), head: *head, merged })
        });
        let merged = |open: &Pull| plan.merges.iter().any(|merge| merge.pull == open.number);
        let tips = plan.merges.iter().filter_map(|merge| Lane::of(merge.pull));
        let removed = |kept: &Checkout| plan.removals.iter().any(|removal| removal.checkout == kept.path);
        let resumed =
            Session { running: vec![Pid::new(NonZeroU32::MAX)], quiet: Elapsed::default(), working: Working::Idle };
        Observed {
            landed: landed.into_iter().chain(lands).collect(),
            pulls: current.iter().filter(|open| !merged(open)).cloned().collect(),
            runs: ran,
            queued,
            escalated: escalated.into_iter().chain(plan.escalations.iter().map(|raised| raised.pull)).collect(),
            held,
            main: tips.map(|lane| *self.merged.at(lane)).next_back().or(main),
            installed: plan.install.and_then(|head| Versioned::read(&head.to_string())).or(installed),
            checkouts: checkouts.into_iter().filter(|kept| !removed(kept)).collect(),
            work: plan.restart.as_ref().map(|_restarted| resumed).or(work),
        }
    }

    fn reconciled(&self, merge: Mergeable, ran: &[Ran]) -> Plan {
        self.observed(&[Opening { head: Head::New, merge }], ran).reconciled()
    }

    fn raised(&self, cause: Cause) -> Raised {
        Raised { pull: Lane::One.number(), head: self.head(Head::New), cause }
    }

    fn dispatched(&self) -> Plan {
        Plan {
            dispatches: vec![Dispatch { pull: Lane::One.number(), branch: self.branches.one.clone() }],
            ..Plans::none()
        }
    }
}

impl Plans {
    fn none() -> Plan {
        Plan::default()
    }

    fn escalated(raised: Raised) -> Plan {
        Plan { escalations: vec![raised], ..Plans::none() }
    }

    fn repeated(first: &Plan, again: &Plan) -> Plan {
        Plan {
            install: first.install.filter(|head| again.install == Some(*head)),
            cancels: Plans::shared(&first.cancels, &again.cancels),
            updates: Plans::shared(&first.updates, &again.updates),
            dispatches: Plans::shared(&first.dispatches, &again.dispatches),
            escalations: Plans::shared(&first.escalations, &again.escalations),
            merges: Plans::shared(&first.merges, &again.merges),
            removals: Plans::shared(&first.removals, &again.removals),
            restart: first.restart.clone().filter(|_restarted| again.restart.is_some()),
        }
    }

    fn shared<T: PartialEq + Clone>(first: &[T], again: &[T]) -> Vec<T> {
        first.iter().filter(|done| again.contains(done)).cloned().collect()
    }
}

impl Ran {
    fn any() -> Drawn<Ran> {
        let attempts = [NonZeroU32::MIN, NonZeroU32::MIN.saturating_add(1)].map(Attempt::new);
        Drawn::of((
            Drawn::chosen(Lane::VARIANTS.to_vec()),
            Drawn::chosen(Head::VARIANTS.to_vec()),
            Drawn::chosen(Workflow::VARIANTS.to_vec()),
            Drawn::chosen(attempts.to_vec()),
            Drawn::chosen(Status::VARIANTS.to_vec()),
            Drawn::chosen(Ran::ages()),
        ))
        .mapped(|(lane, head, workflow, attempt, status, since)| Ran {
            lane,
            head,
            workflow,
            attempt,
            status,
            since,
        })
    }

    fn ages() -> Vec<Elapsed> {
        [0, 5, 19, 20, 25, 30].map(|count| Elapsed::from(Duration::from_mins(count))).to_vec()
    }
}

impl Opening {
    fn any() -> Drawn<Opening> {
        Drawn::of((Drawn::chosen(Head::VARIANTS.to_vec()), Drawn::chosen(Mergeable::VARIANTS.to_vec())))
            .mapped(|(head, merge)| Opening { head, merge })
    }
}

#[derive(Clone, Copy, Debug)]
struct Placed {
    lane: Lane,
    head: Head,
}

impl Placed {
    fn some() -> Drawn<Vec<Placed>> {
        Drawn::of((Drawn::chosen(Lane::VARIANTS.to_vec()), Drawn::chosen(Head::VARIANTS.to_vec())))
            .mapped(|(lane, head)| Placed { lane, head })
            .many(0..=2)
    }
}

test_failure::round_trips! {
    spelled CommitSha => "[0-9a-f]{40}";
    spelled Repository => "[A-Za-z0-9_-]{1,8}/[A-Za-z0-9_-]{1,8}(\\.[A-Za-z0-9_-]{1,4}){0,2}";
    spelled Branch => "[a-z0-9][a-z0-9-]{0,8}(/[a-z0-9][a-z0-9-]{0,8}){1,3}";
}

#[test]
fn once_its_actions_are_applied_reconciling_again_repeats_none_of_them() -> Result<ExitCode, Failed> {
    let cases = Drawn::of((
        Opening::any().many(0..=2),
        Ran::any().many(0..8),
        Drawn::<bool>::any(),
        Placed::some(),
        Placed::some(),
        Drawn::of((Drawn::of((Drawn::<bool>::any(), Drawn::<bool>::any())), Drawn::chosen(Ran::ages()))).maybe(),
    ));
    Passed::always(&cases, |(openings, runs, current, landings, checkouts, work)| {
        let fixtures = Fixtures::new()?;
        let seen = fixtures.observed(&openings, &runs);
        let session = |((live, working), quiet): ((bool, bool), Elapsed)| Session {
            running: live.then_some(Pid::new(NonZeroU32::MIN)).into_iter().collect(),
            quiet,
            working: if working { Working::Live } else { Working::Idle },
        };
        let observed = Observed {
            installed: Versioned::read(&if current { fixtures.main } else { fixtures.moved }.to_string()),
            landed: landings.iter().map(|placed| fixtures.landed(placed.lane, placed.head)).collect(),
            checkouts: checkouts.iter().map(|placed| fixtures.checkout(placed.lane, placed.head)).collect(),
            work: work.map(session),
            ..seen
        };
        let first = observed.reconciled();
        let again = fixtures.applied(observed, &first).reconciled();
        Passed::equal(&(Plans::repeated(&first, &again), &first, &again), &(Plans::none(), &first, &again))
    })
}

#[test]
fn a_head_gets_one_mutants_run_once_its_ci_is_green_though_an_older_head_had_one_and_none_before()
-> Result<ExitCode, Failed> {
    let fixtures = Fixtures::new()?;
    let older = Ran::first(Head::Old, Workflow::Mutants, Status::Passed);
    let ci = |status| [older, Ran::first(Head::New, Workflow::Ci, status)];
    let judged = [Status::Active, Status::Failed, Status::Passed].map(|status| {
        let runs = ci(status);
        fixtures.reconciled(Mergeable::Clean, &runs)
    });
    Passed::equal(&judged, &[Plans::none(), Plans::none(), fixtures.dispatched()])
}

#[test]
fn a_run_on_a_superseded_head_is_cancelled_and_the_current_head_gets_its_own_once_its_ci_is_green()
-> Result<ExitCode, Failed> {
    let fixtures = Fixtures::new()?;
    let stale = Ran::first(Head::Old, Workflow::Mutants, Status::Active);
    let running = [stale, Ran::first(Head::New, Workflow::Ci, Status::Active)];
    let green = [stale, Ran::first(Head::New, Workflow::Ci, Status::Passed)];
    let cancels = vec![RunId::new(NonZeroU64::MIN)];
    Passed::equal(
        &[fixtures.reconciled(Mergeable::Clean, &running), fixtures.reconciled(Mergeable::Clean, &green)],
        &[Plan { cancels: cancels.clone(), ..Plans::none() }, Plan { cancels, ..fixtures.dispatched() }],
    )
}

#[test]
fn a_green_pull_held_on_an_open_question_or_conflicting_with_main_gets_no_mutants_run() -> Result<ExitCode, Failed> {
    let fixtures = Fixtures::new()?;
    let runs = [Ran::first(Head::New, Workflow::Ci, Status::Passed)];
    let observed = fixtures.observed(&[Opening { head: Head::New, merge: Mergeable::Clean }], &runs);
    let held = Observed { held: vec![Lane::One.number()], ..observed };
    let conflicting = Plans::escalated(fixtures.raised(Cause::Conflicting));
    Passed::equal(
        &[held.reconciled(), fixtures.reconciled(Mergeable::Conflicting, &runs)],
        &[Plans::none(), conflicting],
    )
}

#[test]
fn a_mutants_run_already_on_the_head_is_never_started_twice() -> Result<ExitCode, Failed> {
    let fixtures = Fixtures::new()?;
    let runs =
        [Ran::first(Head::New, Workflow::Mutants, Status::Active), Ran::first(Head::New, Workflow::Ci, Status::Passed)];
    Passed::equal(&fixtures.reconciled(Mergeable::Clean, &runs), &Plans::none())
}

#[test]
fn green_on_an_older_head_merges_nothing_whatever_was_reported_done() -> Result<ExitCode, Failed> {
    let fixtures = Fixtures::new()?;
    let runs = [
        Ran::first(Head::Old, Workflow::Mutants, Status::Passed),
        Ran::first(Head::Old, Workflow::Ci, Status::Passed),
        Ran::first(Head::New, Workflow::Ci, Status::Active),
        Ran::first(Head::New, Workflow::Mutants, Status::Active),
    ];
    Passed::equal(&fixtures.reconciled(Mergeable::Clean, &runs), &Plans::none())
}

#[test]
fn a_failure_on_an_older_head_is_not_judged_against_the_current_one() -> Result<ExitCode, Failed> {
    let fixtures = Fixtures::new()?;
    let runs = [
        Ran::first(Head::Old, Workflow::Ci, Status::Failed),
        Ran::first(Head::New, Workflow::Ci, Status::Active),
        Ran::first(Head::New, Workflow::Mutants, Status::Active),
    ];
    Passed::equal(&fixtures.reconciled(Mergeable::Clean, &runs), &Plans::none())
}

#[test]
fn a_green_that_came_from_a_rerun_is_escalated_and_never_merged() -> Result<ExitCode, Failed> {
    let fixtures = Fixtures::new()?;
    let runs = [
        Ran::first(Head::New, Workflow::Ci, Status::Passed).rerun(),
        Ran::first(Head::New, Workflow::Mutants, Status::Passed),
    ];
    let raised = fixtures.raised(Cause::Rerun(Workflow::Ci));
    Passed::equal(&fixtures.reconciled(Mergeable::Clean, &runs), &Plans::escalated(raised))
}

#[test]
fn a_failure_is_left_to_its_worker_until_the_previous_head_failed_too_and_an_escalated_pull_is_not_raised_again()
-> Result<ExitCode, Failed> {
    let fixtures = Fixtures::new()?;
    let failed = |head| Ran::first(head, Workflow::Ci, Status::Failed);
    let waiting = Ran::first(Head::New, Workflow::Mutants, Status::Active);
    let opened = [Opening { head: Head::New, merge: Mergeable::Clean }];
    let once = fixtures.observed(&opened, &[failed(Head::New), waiting]);
    let after = fixtures.observed(&opened, &[failed(Head::New), failed(Head::Other), waiting]);
    let between =
        [failed(Head::Old), Ran::first(Head::Other, Workflow::Ci, Status::Passed), failed(Head::New), waiting];
    let mended = fixtures.observed(&opened, &between);
    let repeated = fixtures.observed(&opened, &[failed(Head::Old), failed(Head::New), waiting]);
    let seen = Observed { escalated: vec![Lane::One.number()], ..repeated.clone() };
    let raised = Plans::escalated(fixtures.raised(Cause::Repeated(Workflow::Ci)));
    Passed::equal(
        &[once.reconciled(), after.reconciled(), mended.reconciled(), repeated.reconciled(), seen.reconciled()],
        &[Plans::none(), Plans::none(), Plans::none(), raised, Plans::none()],
    )
}

#[test]
fn both_gates_green_on_the_head_merge_it_or_update_it_when_behind() -> Result<ExitCode, Failed> {
    let fixtures = Fixtures::new()?;
    let runs =
        [Ran::first(Head::New, Workflow::Ci, Status::Passed), Ran::first(Head::New, Workflow::Mutants, Status::Passed)];
    let landed = Mergeable::VARIANTS.iter().map(|merge| fixtures.reconciled(*merge, &runs)).collect::<Vec<_>>();
    let expected = vec![
        Plan { merges: vec![Merge { pull: Lane::One.number(), head: fixtures.head(Head::New) }], ..Plans::none() },
        Plan { updates: vec![Lane::One.number()], ..Plans::none() },
        Plans::escalated(fixtures.raised(Cause::Conflicting)),
    ];
    Passed::equal(&landed, &expected)
}

#[test]
fn a_green_pull_held_on_an_open_question_is_never_merged() -> Result<ExitCode, Failed> {
    let fixtures = Fixtures::new()?;
    let runs =
        [Ran::first(Head::New, Workflow::Ci, Status::Passed), Ran::first(Head::New, Workflow::Mutants, Status::Passed)];
    let observed = fixtures.observed(&[Opening { head: Head::New, merge: Mergeable::Clean }], &runs);
    let held = Observed { held: vec![Lane::One.number()], ..observed };
    Passed::equal(&held.reconciled(), &Plans::none())
}

#[test]
fn a_pull_behind_main_is_updated_at_once_and_its_doomed_head_gets_no_mutants_run_even_when_green()
-> Result<ExitCode, Failed> {
    let fixtures = Fixtures::new()?;
    let judged = [Status::Failed, Status::Passed].map(|status| {
        let runs = [Ran::first(Head::New, Workflow::Ci, status)];
        fixtures.reconciled(Mergeable::Behind, &runs)
    });
    let updated = Plan { updates: vec![Lane::One.number()], ..Plans::none() };
    Passed::equal(&judged, &[updated.clone(), updated])
}

#[test]
fn a_checkout_at_its_merged_head_is_removed_but_one_at_another_head_or_with_an_open_pull_on_its_branch_is_kept()
-> Result<ExitCode, Failed> {
    let fixtures = Fixtures::new()?;
    let observed = Observed {
        landed: vec![fixtures.landed(Lane::One, Head::New), fixtures.landed(Lane::Two, Head::New)],
        checkouts: vec![
            fixtures.checkout(Lane::One, Head::New),
            fixtures.checkout(Lane::One, Head::Old),
            fixtures.checkout(Lane::Two, Head::New),
        ],
        ..fixtures.observed(&[], &[])
    };
    let reopened = Observed {
        pulls: vec![fixtures.pull(Lane::One, Opening { head: Head::Other, merge: Mergeable::Clean })],
        ..observed.clone()
    };
    let removed = vec![fixtures.removal(Lane::One, Head::New), fixtures.removal(Lane::Two, Head::New)];
    let kept = vec![fixtures.removal(Lane::Two, Head::New)];
    Passed::equal(
        &[observed.reconciled(), reopened.reconciled()],
        &[Plan { removals: removed, ..Plans::none() }, Plan { removals: kept, ..Plans::none() }],
    )
}

#[test]
fn main_ahead_of_the_installed_binary_or_an_unversioned_install_installs_main_and_an_unseen_main_installs_nothing()
-> Result<ExitCode, Failed> {
    let fixtures = Fixtures::new()?;
    let observed = fixtures.observed(&[], &[]);
    let stale = Observed { installed: Versioned::read(&fixtures.moved.to_string()), ..observed.clone() };
    let unversioned = Observed { installed: None, ..observed.clone() };
    let unseen = Observed { main: None, ..stale.clone() };
    Passed::equal(
        &[observed.reconciled(), stale.reconciled(), unversioned.reconciled(), unseen.reconciled()],
        &[
            Plans::none(),
            Plan { install: Some(fixtures.main), ..Plans::none() },
            Plan { install: Some(fixtures.main), ..Plans::none() },
            Plans::none(),
        ],
    )
}

#[test]
fn a_quiet_work_session_wakes_only_for_a_failure_it_has_not_heard_and_a_live_one_with_no_check_running_is_replaced()
-> Result<ExitCode, Failed> {
    let fixtures = Fixtures::new()?;
    let pid = Pid::new(NonZeroU32::MIN);
    let opening = [Opening { head: Head::New, merge: Mergeable::Clean }];
    let observed = |ran: Ran| fixtures.observed(&opening, &[ran]);
    let minutes = |count| Elapsed::from(Duration::from_mins(count));
    let failed = Ran::first(Head::New, Workflow::Ci, Status::Failed);
    let active = Ran::first(Head::New, Workflow::Ci, Status::Active);
    let [fresh, heard, spoken, checking] =
        [failed.aged(minutes(5)), failed.aged(minutes(25)), failed.aged(minutes(20)), active].map(observed);
    let restarts = [Vec::new(), vec![pid]].map(|running| {
        [minutes(19), minutes(20)].map(|quiet| {
            let session = Session { running: running.clone(), quiet, working: Working::Idle };
            [&fresh, &heard, &spoken, &checking]
                .map(|seen| Observed { work: Some(session.clone()), ..seen.clone() }.reconciled().restart)
        })
    });
    let woken = Decision::Failed { pull: Lane::One.number(), head: fixtures.head(Head::New), workflow: Workflow::Ci };
    let replaced = Some(Restart::Replace { pids: vec![pid], decisions: vec![woken] });
    Passed::equal(
        &restarts,
        &[
            [[None, None, None, None], [Some(Restart::Resume(vec![woken])), None, None, None]],
            [[None, None, None, None], [replaced, None, None, None]],
        ],
    )
}

#[test]
fn a_live_session_whose_task_still_writes_is_never_replaced_an_exited_one_is_finished_whatever_it_left_behind_and_none_is_woken_with_nothing_to_decide()
-> Result<ExitCode, Failed> {
    let fixtures = Fixtures::new()?;
    let pid = Pid::new(NonZeroU32::MIN);
    let minutes = |count| Elapsed::from(Duration::from_mins(count));
    let opening = [Opening { head: Head::New, merge: Mergeable::Clean }];
    let failed = Ran::first(Head::New, Workflow::Ci, Status::Failed);
    let decided = fixtures.observed(&opening, &[failed.aged(minutes(5))]);
    let settled = fixtures.observed(&opening, &[failed.aged(minutes(25))]);
    let restart = |seen: &Observed, running: Vec<Pid>, working| {
        let session = Session { running, quiet: minutes(20), working };
        Observed { work: Some(session), ..seen.clone() }.reconciled().restart
    };
    let woken = Decision::Failed { pull: Lane::One.number(), head: fixtures.head(Head::New), workflow: Workflow::Ci };
    Passed::equal(
        &[
            restart(&decided, vec![pid], Working::Live),
            restart(&settled, vec![pid], Working::Idle),
            restart(&settled, Vec::new(), Working::Idle),
            restart(&decided, vec![pid], Working::Idle),
            restart(&decided, Vec::new(), Working::Live),
        ],
        &[
            None,
            None,
            None,
            Some(Restart::Replace { pids: vec![pid], decisions: vec![woken] }),
            Some(Restart::Resume(vec![woken])),
        ],
    )
}

#[test]
fn an_exited_session_wakes_to_carry_on_with_queued_work_no_escalation_blocks_and_a_live_one_is_left_alone()
-> Result<ExitCode, Failed> {
    let fixtures = Fixtures::new()?;
    let pid = Pid::new(NonZeroU32::MIN);
    let minutes = |count| Elapsed::from(Duration::from_mins(count));
    let seen = fixtures.observed(&[], &[]);
    let restart = |running: Vec<Pid>, queued, quiet| {
        let session = Session { running, quiet, working: Working::Idle };
        Observed { work: Some(session), queued, ..seen.clone() }.reconciled().restart
    };
    Passed::equal(
        &[
            restart(Vec::new(), Queued::Waiting, minutes(20)),
            restart(Vec::new(), Queued::Empty, minutes(20)),
            restart(vec![pid], Queued::Waiting, minutes(20)),
            restart(Vec::new(), Queued::Waiting, minutes(19)),
        ],
        &[Some(Restart::Resume(vec![Decision::Continue])), None, None, None],
    )
}

#[test]
fn a_quiet_work_session_wakes_for_a_merge_made_now_or_landed_since_it_last_spoke() -> Result<ExitCode, Failed> {
    let fixtures = Fixtures::new()?;
    let minutes = |count| Elapsed::from(Duration::from_mins(count));
    let quiet = Session { running: Vec::new(), quiet: minutes(20), working: Working::Idle };
    let green =
        [Ran::first(Head::New, Workflow::Ci, Status::Passed), Ran::first(Head::New, Workflow::Mutants, Status::Passed)];
    let merging = fixtures.observed(&[Opening { head: Head::New, merge: Mergeable::Clean }], &green);
    let landed = |age: Elapsed| Observed {
        landed: vec![Landed { merged: Some(age), ..fixtures.landed(Lane::Two, Head::New) }],
        work: Some(quiet.clone()),
        ..fixtures.observed(&[], &[])
    };
    let merged = |lane: Lane| Some(Restart::Resume(vec![Decision::Merged { pull: lane.number() }]));
    Passed::equal(
        &[
            Observed { work: Some(quiet.clone()), ..merging }.reconciled().restart,
            landed(minutes(5)).reconciled().restart,
            landed(minutes(25)).reconciled().restart,
        ],
        &[merged(Lane::One), merged(Lane::Two), None],
    )
}
