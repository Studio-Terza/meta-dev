use std::num::{NonZeroU32, NonZeroU64};
use std::process::ExitCode;
use std::time::Duration;

use dispatch_ports::Pid;
use file_ports::Location;
use gh_ports::{CommitSha, PullNumber, RunId, RunStatus as Status, Workflow};
use git_ports::Branch;
use proptest::prelude::*;
use proptest::sample::select;
use proptest::test_runner::{Config, RngSeed};
use reconcile::{Action, Attempt, Cause, Checkout, Landed, Mergeable, Observed, Pull, Raised, Run, Session, Tending};
use strum::VariantArray;
use test_failure::{Failed, Passed};
use timer_ports::Elapsed;

#[derive(VariantArray, Clone, Copy, Debug, PartialEq, Eq)]
enum Lane {
    One,
    Two,
}

#[derive(VariantArray, Clone, Copy, Debug, PartialEq, Eq)]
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
}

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
        Ran { lane: Lane::One, head, workflow, attempt: Attempt::new(NonZeroU32::MIN), status }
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
        });
        Observed {
            pulls: pulls.collect(),
            runs: runs.collect(),
            escalated: Vec::new(),
            held: Vec::new(),
            main: Some(self.main),
            installed: Some(self.main),
            landed: Vec::new(),
            checkouts: Vec::new(),
        }
    }

    fn landed(&self, lane: Lane, head: Head) -> Landed {
        Landed { number: lane.number(), branch: self.branches.at(lane).clone(), head: self.head(head) }
    }

    fn checkout(&self, lane: Lane, head: Head) -> Checkout {
        let path = Location::from(format!("wt-{lane:?}-{head:?}"));
        Checkout { path, branch: self.branches.at(lane).clone(), head: self.head(head) }
    }

    fn removal(&self, lane: Lane, head: Head) -> Action {
        let Checkout { path, branch, .. } = self.checkout(lane, head);
        Action::Remove { pull: lane.number(), checkout: path, branch }
    }

    fn applied(&self, mut observed: Observed, actions: &[Action]) -> Observed {
        let ids = (1..).filter_map(NonZeroU64::new).map(RunId::new);
        let mut fresh = ids.skip(observed.runs.len());
        for action in actions {
            match action {
                Action::Dispatch { pull, branch } => {
                    let next = fresh.next();
                    let tip = observed.pulls.iter().find(|open| open.number == *pull).map(|open| open.head);
                    let started = next.zip(tip).map(|(id, head)| Run {
                        id,
                        branch: branch.clone(),
                        head,
                        workflow: Workflow::Mutants,
                        attempt: Attempt::new(NonZeroU32::MIN),
                        status: Status::Active,
                    });
                    observed.runs.extend(started);
                }
                Action::Cancel(cancelled) => {
                    let found = observed.runs.iter_mut().filter(|run| run.id == *cancelled);
                    found.for_each(|run| run.status = Status::Cancelled);
                }
                Action::Update(updated) => {
                    let head = Lane::of(*updated).map(|lane| *self.updated.at(lane));
                    let found = observed.pulls.iter_mut().filter(|open| open.number == *updated);
                    found.zip(head).for_each(|(open, moved)| {
                        *open = Pull { head: moved, merge: Mergeable::Clean, ..open.clone() };
                    });
                }
                Action::Merge { pull: landed, head } => {
                    let merged = observed.pulls.iter().filter(|open| open.number == *landed);
                    let lands: Vec<Landed> = merged
                        .map(|open| Landed { number: open.number, branch: open.branch.clone(), head: *head })
                        .collect();
                    observed.landed.extend(lands);
                    observed.pulls.retain(|open| open.number != *landed);
                    observed.main = Lane::of(*landed).map(|lane| *self.merged.at(lane)).or(observed.main);
                }
                Action::Escalate(raised) => observed.escalated.push(raised.pull),
                Action::Install(head) => observed.installed = Some(*head),
                Action::Remove { checkout, .. } => observed.checkouts.retain(|kept| kept.path != *checkout),
            }
        }
        observed
    }

    fn reconciled(&self, merge: Mergeable, ran: &[Ran]) -> Vec<Action> {
        self.observed(&[Opening { head: Head::New, merge }], ran).reconciled()
    }

    fn raised(&self, cause: Cause) -> Raised {
        Raised { pull: Lane::One.number(), head: self.head(Head::New), cause }
    }

    fn dispatch(&self) -> Action {
        Action::Dispatch { pull: Lane::One.number(), branch: self.branches.one.clone() }
    }
}

impl Ran {
    fn any() -> impl Strategy<Value = Ran> {
        let attempts = [NonZeroU32::MIN, NonZeroU32::MIN.saturating_add(1)].map(Attempt::new);
        (
            select(Lane::VARIANTS),
            select(Head::VARIANTS),
            select(Workflow::VARIANTS),
            select(attempts.to_vec()),
            select(Status::VARIANTS),
        )
            .prop_map(|(lane, head, workflow, attempt, status)| Ran { lane, head, workflow, attempt, status })
    }
}

impl Opening {
    fn any() -> impl Strategy<Value = Opening> {
        (select(Head::VARIANTS), select(Mergeable::VARIANTS)).prop_map(|(head, merge)| Opening { head, merge })
    }
}

proptest! {
    #![proptest_config(Config { failure_persistence: None, rng_seed: RngSeed::Fixed(0), ..Config::default() })]
    #[test]
    fn once_its_actions_are_applied_reconciling_again_repeats_none_of_them(
        openings in proptest::collection::vec(Opening::any(), 0..=2),
        runs in proptest::collection::vec(Ran::any(), 0..8),
        current in any::<bool>(),
        landings in proptest::collection::vec((select(Lane::VARIANTS), select(Head::VARIANTS)), 0..=2),
        checkouts in proptest::collection::vec((select(Lane::VARIANTS), select(Head::VARIANTS)), 0..=2),
    ) {
        let fixtures = Fixtures::new().map_err(|failed| TestCaseError::fail(format!("{failed:?}")))?;
        let seen = fixtures.observed(&openings, &runs);
        let observed = Observed {
            installed: Some(if current { fixtures.main } else { fixtures.moved }),
            landed: landings.iter().map(|(lane, head)| fixtures.landed(*lane, *head)).collect(),
            checkouts: checkouts.iter().map(|(lane, head)| fixtures.checkout(*lane, *head)).collect(),
            ..seen
        };
        let first = observed.reconciled();
        let again = fixtures.applied(observed, &first).reconciled();
        prop_assert!(first.iter().all(|action| !again.contains(action)), "{first:?} then {again:?}");
    }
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
    Passed::equal(&judged, &[Vec::new(), Vec::new(), vec![fixtures.dispatch()]])
}

#[test]
fn a_run_on_a_superseded_head_is_cancelled_and_the_current_head_gets_its_own_once_its_ci_is_green()
-> Result<ExitCode, Failed> {
    let fixtures = Fixtures::new()?;
    let stale = Ran::first(Head::Old, Workflow::Mutants, Status::Active);
    let running = [stale, Ran::first(Head::New, Workflow::Ci, Status::Active)];
    let green = [stale, Ran::first(Head::New, Workflow::Ci, Status::Passed)];
    let cancel = Action::Cancel(RunId::new(NonZeroU64::MIN));
    Passed::equal(
        &[fixtures.reconciled(Mergeable::Clean, &running), fixtures.reconciled(Mergeable::Clean, &green)],
        &[vec![cancel.clone()], vec![cancel, fixtures.dispatch()]],
    )
}

#[test]
fn a_green_pull_held_on_an_open_question_or_conflicting_with_main_gets_no_mutants_run() -> Result<ExitCode, Failed> {
    let fixtures = Fixtures::new()?;
    let runs = [Ran::first(Head::New, Workflow::Ci, Status::Passed)];
    let observed = fixtures.observed(&[Opening { head: Head::New, merge: Mergeable::Clean }], &runs);
    let held = Observed { held: vec![Lane::One.number()], ..observed };
    let conflicting = vec![Action::Escalate(fixtures.raised(Cause::Conflicting))];
    Passed::equal(&[held.reconciled(), fixtures.reconciled(Mergeable::Conflicting, &runs)], &[Vec::new(), conflicting])
}

#[test]
fn a_mutants_run_already_on_the_head_is_never_started_twice() -> Result<ExitCode, Failed> {
    let fixtures = Fixtures::new()?;
    let runs =
        [Ran::first(Head::New, Workflow::Mutants, Status::Active), Ran::first(Head::New, Workflow::Ci, Status::Passed)];
    Passed::equal(&fixtures.reconciled(Mergeable::Clean, &runs), &Vec::new())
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
    Passed::equal(&fixtures.reconciled(Mergeable::Clean, &runs), &Vec::new())
}

#[test]
fn a_failure_on_an_older_head_is_not_judged_against_the_current_one() -> Result<ExitCode, Failed> {
    let fixtures = Fixtures::new()?;
    let runs = [
        Ran::first(Head::Old, Workflow::Ci, Status::Failed),
        Ran::first(Head::New, Workflow::Ci, Status::Active),
        Ran::first(Head::New, Workflow::Mutants, Status::Active),
    ];
    Passed::equal(&fixtures.reconciled(Mergeable::Clean, &runs), &Vec::new())
}

#[test]
fn a_green_that_came_from_a_rerun_is_escalated_and_never_merged() -> Result<ExitCode, Failed> {
    let fixtures = Fixtures::new()?;
    let runs = [
        Ran::first(Head::New, Workflow::Ci, Status::Passed).rerun(),
        Ran::first(Head::New, Workflow::Mutants, Status::Passed),
    ];
    let raised = fixtures.raised(Cause::Rerun(Workflow::Ci));
    Passed::equal(&fixtures.reconciled(Mergeable::Clean, &runs), &vec![Action::Escalate(raised)])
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
    let raised = Action::Escalate(fixtures.raised(Cause::Repeated(Workflow::Ci)));
    Passed::equal(
        &[once.reconciled(), after.reconciled(), mended.reconciled(), repeated.reconciled(), seen.reconciled()],
        &[Vec::new(), Vec::new(), Vec::new(), vec![raised], Vec::new()],
    )
}

#[test]
fn both_gates_green_on_the_head_merge_it_or_update_it_when_behind() -> Result<ExitCode, Failed> {
    let fixtures = Fixtures::new()?;
    let runs =
        [Ran::first(Head::New, Workflow::Ci, Status::Passed), Ran::first(Head::New, Workflow::Mutants, Status::Passed)];
    let landed = Mergeable::VARIANTS.iter().map(|merge| fixtures.reconciled(*merge, &runs)).collect::<Vec<_>>();
    let expected = vec![
        vec![Action::Merge { pull: Lane::One.number(), head: fixtures.head(Head::New) }],
        vec![Action::Update(Lane::One.number())],
        vec![Action::Escalate(fixtures.raised(Cause::Conflicting))],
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
    Passed::equal(&held.reconciled(), &Vec::new())
}

#[test]
fn a_pull_behind_main_is_updated_at_once_and_its_doomed_head_gets_no_mutants_run_even_when_green()
-> Result<ExitCode, Failed> {
    let fixtures = Fixtures::new()?;
    let judged = [Status::Failed, Status::Passed].map(|status| {
        let runs = [Ran::first(Head::New, Workflow::Ci, status)];
        fixtures.reconciled(Mergeable::Behind, &runs)
    });
    let updated = vec![Action::Update(Lane::One.number())];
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
    Passed::equal(&[observed.reconciled(), reopened.reconciled()], &[removed, kept])
}

#[test]
fn main_ahead_of_the_installed_binary_or_an_unversioned_install_installs_main_and_an_unseen_main_installs_nothing()
-> Result<ExitCode, Failed> {
    let fixtures = Fixtures::new()?;
    let observed = fixtures.observed(&[], &[]);
    let stale = Observed { installed: Some(fixtures.moved), ..observed.clone() };
    let unversioned = Observed { installed: None, ..observed.clone() };
    let unseen = Observed { main: None, ..stale.clone() };
    Passed::equal(
        &[observed.reconciled(), stale.reconciled(), unversioned.reconciled(), unseen.reconciled()],
        &[Vec::new(), vec![Action::Install(fixtures.main)], vec![Action::Install(fixtures.main)], Vec::new()],
    )
}

#[test]
fn a_work_session_quiet_for_twenty_minutes_is_resumed_or_if_its_process_lives_with_no_check_running_replaced()
-> Result<ExitCode, Failed> {
    let fixtures = Fixtures::new()?;
    let pid = Pid::new(NonZeroU32::MIN);
    let minutes = |count: u64| Elapsed::from(Duration::from_mins(count));
    let runs = |status| fixtures.observed(&[], &[Ran::first(Head::New, Workflow::Ci, status)]).runs;
    let [checking, settled] = [Status::Active, Status::Passed].map(runs);
    let tended = [Vec::new(), vec![pid]].map(|running| {
        [minutes(19), minutes(20)].map(|quiet| {
            let session = Session { running: running.clone(), quiet };
            [&checking, &settled].map(|seen| session.tended(seen.iter().map(|run| run.status)))
        })
    });
    let working = || [Tending::Working, Tending::Working];
    Passed::equal(
        &tended,
        &[
            [working(), [Tending::Resume, Tending::Resume]],
            [working(), [Tending::Working, Tending::Replace(vec![pid])]],
        ],
    )
}
