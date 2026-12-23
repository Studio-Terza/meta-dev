use std::fmt::Display;
use std::str::FromStr;

use design_ports::Versioned;
use file_ports::{Location, Text};
use gh_ports::{CommitSha, PullNumber, Repository, RunId, RunStatus as Status, Workflow};
use git_ports::Branch;
use grammar::Grammar;
use number_ports::{Count, Ordinal};
use reconcile::{Cause, Checkout, Dispatch, Landed, Merge, Mergeable, Observed, Plan, Pull, Raised, Removal, Run};
use test_failure::{Drawn, Failed, Passed, Pattern};
use timer_ports::{Elapsed, Minutes};
use toml_derive::Configured;
use toml_ports::Configured;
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
    attempt: Ordinal,
    status: Status,
    since: Elapsed,
}

#[derive(Debug)]
struct Plans;

#[derive(Debug, serde::Deserialize)]
struct Lanes<T> {
    one: T,
    two: T,
}

#[derive(Debug, serde::Deserialize)]
struct Heads<T> {
    old: T,
    new: T,
    other: T,
}

#[derive(Configured, Debug, serde::Deserialize)]
#[configured("fixtures.toml")]
struct Named {
    main: Text,
    moved: Text,
    heads: Heads<Text>,
    updated: Lanes<Text>,
    merged: Lanes<Text>,
    branches: Lanes<Text>,
    drawn: Sampled,
    spelled: Spellings,
}

#[derive(Debug, serde::Deserialize)]
struct Sampled {
    ages: Vec<Minutes>,
    openings: Count,
    runs: Count,
    placed: Count,
}

#[derive(Debug, serde::Deserialize)]
struct Spellings {
    sha: Pattern,
    repository: Pattern,
    branch: Pattern,
}

#[derive(Debug)]
struct Fixtures {
    heads: Heads<CommitSha>,
    main: CommitSha,
    moved: CommitSha,
    updated: Lanes<CommitSha>,
    merged: Lanes<CommitSha>,
    branches: Lanes<Branch>,
}

impl Lanes<Text> {
    fn parsed<Held: FromStr<Err: Display>>(&self) -> Result<Lanes<Held>, Failed> {
        Ok(Lanes { one: self.one.as_ref().parse()?, two: self.two.as_ref().parse()? })
    }
}

impl<T> Lanes<T> {
    fn made<Held>(&self, lane: Lane, built: impl FnOnce(&T) -> Held) -> Held {
        match lane {
            Lane::One => built(&self.one),
            Lane::Two => built(&self.two),
        }
    }
}

impl Lane {
    fn number(self) -> PullNumber {
        PullNumber::new(match self {
            Lane::One => Ordinal::default(),
            Lane::Two => Ordinal::default().next(),
        })
    }

    fn of(pull: PullNumber) -> Option<Lane> {
        Lane::every().into_iter().find(|lane| lane.number() == pull)
    }
}

impl Ran {
    fn first(head: Head, workflow: Workflow, status: Status) -> Ran {
        Ran { lane: Lane::One, head, workflow, attempt: Ordinal::default(), status, since: Elapsed::default() }
    }

    fn rerun(self) -> Ran {
        Ran { attempt: self.attempt.next(), ..self }
    }
}

impl Fixtures {
    fn new() -> Result<Fixtures, Failed> {
        let Named { main, moved, heads: Heads { old, new, other }, updated, merged, branches, .. } =
            Named::configured()?;
        Ok(Fixtures {
            heads: Heads { old: old.as_ref().parse()?, new: new.as_ref().parse()?, other: other.as_ref().parse()? },
            main: main.as_ref().parse()?,
            moved: moved.as_ref().parse()?,
            updated: updated.parsed()?,
            merged: merged.parsed()?,
            branches: branches.parsed()?,
        })
    }

    fn placed<Held>(&self, lane: Lane, head: Head, built: impl FnOnce(PullNumber, Branch, CommitSha) -> Held) -> Held {
        let Heads { old, new, other } = self.heads;
        let sha = match head {
            Head::Old => old,
            Head::New => new,
            Head::Other => other,
        };
        built(lane.number(), self.branches.made(lane, Branch::clone), sha)
    }

    fn pull(&self, lane: Lane, Opening { head: at, merge }: Opening) -> Pull {
        self.placed(lane, at, |number, branch, head| Pull { number, branch, head, merge })
    }

    fn ids() -> impl Iterator<Item = RunId> {
        Ordinal::every().map(RunId::new)
    }

    fn observed(&self, openings: &[Opening], ran: &[Ran]) -> Observed {
        let pulls = Lane::every().into_iter().zip(openings).map(|(lane, opening)| self.pull(lane, *opening));
        let ids = Fixtures::ids();
        let runs = ids.zip(ran).map(|(id, seeded)| {
            let Ran { lane, head: at, workflow, attempt, status, since } = *seeded;
            self.placed(lane, at, |_number, branch, head| Run { id, branch, head, workflow, attempt, status, since })
        });
        Observed {
            pulls: pulls.collect(),
            runs: runs.collect(),
            escalated: Vec::new(),
            held: Vec::new(),
            main: Some(self.main),
            installed: Versioned::read(&Text::told(&self.main)),
            landed: Vec::new(),
            checkouts: Vec::new(),
        }
    }

    fn landed(&self, lane: Lane, at: Head) -> Landed {
        self.placed(lane, at, |number, branch, head| Landed { number, branch, head, merged: None })
    }

    fn checkout(&self, lane: Lane, at: Head) -> Checkout {
        let path = Location::from(&Text::told(&Placed { lane, head: at }));
        self.placed(lane, at, |_number, branch, head| Checkout { path, branch, head })
    }

    fn removal(&self, lane: Lane, head: Head) -> Removal {
        let Checkout { path, branch, .. } = self.checkout(lane, head);
        Removal { pull: lane.number(), checkout: path, branch }
    }

    fn applied(&self, observed: Observed, plan: &Plan) -> Observed {
        let Observed { pulls, runs, escalated, held, main, installed, landed, checkouts } = observed;
        let ids = Fixtures::ids().skip(runs.len());
        let started = plan.dispatches.iter().zip(ids).filter_map(|(Dispatch { pull, branch }, id)| {
            let head = pulls.iter().find(|open| open.number == *pull).map(|open| open.head)?;
            let (attempt, since) = (Ordinal::default(), Elapsed::default());
            let workflow = Workflow::Mutants;
            Some(Run { id, branch: branch.clone(), head, workflow, attempt, status: Status::Active, since })
        });
        let cancelled =
            |run: Run| if plan.cancels.contains(&run.id) { Run { status: Status::Cancelled, ..run } } else { run };
        let ran: Vec<Run> = runs.into_iter().chain(started).map(cancelled).collect();
        let moved = |open: Pull| {
            let updated =
                plan.updates.iter().filter(|updated| **updated == open.number).find_map(|updated| Lane::of(*updated));
            match updated.map(|lane| self.updated.made(lane, |head| *head)) {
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
        Observed {
            landed: landed.into_iter().chain(lands).collect(),
            pulls: current.iter().filter(|open| !merged(open)).cloned().collect(),
            runs: ran,
            escalated: escalated.into_iter().chain(plan.escalations.iter().map(|raised| raised.pull)).collect(),
            held,
            main: tips.map(|lane| self.merged.made(lane, |head| *head)).next_back().or(main),
            installed: plan.install.and_then(|head| Versioned::read(&Text::told(&head))).or(installed),
            checkouts: checkouts.into_iter().filter(|kept| !removed(kept)).collect(),
        }
    }

    fn reconciled(&self, merge: Mergeable, ran: &[Ran]) -> Plan {
        self.observed(&[Opening { head: Head::New, merge }], ran).reconciled()
    }

    fn raised(&self, cause: Cause) -> Raised {
        self.placed(Lane::One, Head::New, |pull, _branch, head| Raised { pull, head, cause })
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
        }
    }

    fn shared<T: PartialEq + Clone>(first: &[T], again: &[T]) -> Vec<T> {
        first.iter().filter(|done| again.contains(done)).cloned().collect()
    }
}

impl Ran {
    fn any(ages: Vec<Minutes>) -> Drawn<Ran> {
        let attempts = [Ordinal::default(), Ordinal::default().next()];
        Drawn::of((
            Drawn::chosen(Lane::every()),
            Drawn::chosen(Head::every()),
            Drawn::chosen(Workflow::every()),
            Drawn::chosen(attempts.to_vec()),
            Drawn::chosen(Status::every()),
            Drawn::chosen(ages),
        ))
        .mapped(|(lane, head, workflow, attempt, status, age)| Ran {
            lane,
            head,
            workflow,
            attempt,
            status,
            since: Elapsed::from(age),
        })
    }
}

impl Opening {
    fn any() -> Drawn<Opening> {
        Drawn::of((Drawn::chosen(Head::every()), Drawn::chosen(Mergeable::every())))
            .mapped(|(head, merge)| Opening { head, merge })
    }
}

#[derive(derive_more::Display, Clone, Copy, Debug)]
#[display("wt-{lane:?}-{head:?}")]
struct Placed {
    lane: Lane,
    head: Head,
}

impl Placed {
    fn any() -> Drawn<Placed> {
        Drawn::of((Drawn::chosen(Lane::every()), Drawn::chosen(Head::every())))
            .mapped(|(lane, head)| Placed { lane, head })
    }
}

#[test]
fn every_rendered_value_reads_back_as_it_was_rendered() -> Result<Passed, Failed> {
    let Named { spelled: Spellings { sha, repository, branch }, .. } = Named::configured()?;
    Passed::all([
        Passed::spelled::<CommitSha>(&sha),
        Passed::spelled::<Repository>(&repository),
        Passed::spelled::<Branch>(&branch),
    ])
}

#[test]
fn once_its_actions_are_applied_reconciling_again_repeats_none_of_them() -> Result<Passed, Failed> {
    let Named { drawn: Sampled { ages, openings: most, runs: ran, placed: standing }, .. } = Named::configured()?;
    let fixtures = Fixtures::new()?;
    let cases = Drawn::of((
        Opening::any().many(most),
        Ran::any(ages).many(ran),
        Drawn::chosen(vec![fixtures.main, fixtures.moved]),
        Placed::any().many(standing),
        Placed::any().many(standing),
    ));
    Passed::always(&cases, |(openings, runs, installed, landings, checkouts)| {
        let seen = fixtures.observed(&openings, &runs);
        let observed = Observed {
            installed: Versioned::read(&Text::told(&installed)),
            landed: landings.iter().map(|placed| fixtures.landed(placed.lane, placed.head)).collect(),
            checkouts: checkouts.iter().map(|placed| fixtures.checkout(placed.lane, placed.head)).collect(),
            ..seen
        };
        let first = observed.reconciled();
        let again = fixtures.applied(observed, &first).reconciled();
        Passed::equal(&(Plans::repeated(&first, &again), &first, &again), &(Plans::none(), &first, &again))
    })
}

#[test]
fn a_head_gets_one_mutants_run_once_its_ci_is_green_though_an_older_head_had_one_and_none_before()
-> Result<Passed, Failed> {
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
-> Result<Passed, Failed> {
    let fixtures = Fixtures::new()?;
    let stale = Ran::first(Head::Old, Workflow::Mutants, Status::Active);
    let running = [stale, Ran::first(Head::New, Workflow::Ci, Status::Active)];
    let green = [stale, Ran::first(Head::New, Workflow::Ci, Status::Passed)];
    let cancels = vec![RunId::new(Ordinal::default())];
    Passed::equal(
        &[fixtures.reconciled(Mergeable::Clean, &running), fixtures.reconciled(Mergeable::Clean, &green)],
        &[Plan { cancels: cancels.clone(), ..Plans::none() }, Plan { cancels, ..fixtures.dispatched() }],
    )
}

#[test]
fn a_green_pull_held_on_an_open_question_or_conflicting_with_main_gets_no_mutants_run() -> Result<Passed, Failed> {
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
fn a_mutants_run_already_on_the_head_is_never_started_twice() -> Result<Passed, Failed> {
    let fixtures = Fixtures::new()?;
    let runs =
        [Ran::first(Head::New, Workflow::Mutants, Status::Active), Ran::first(Head::New, Workflow::Ci, Status::Passed)];
    Passed::equal(&fixtures.reconciled(Mergeable::Clean, &runs), &Plans::none())
}

#[test]
fn green_on_an_older_head_merges_nothing_whatever_was_reported_done() -> Result<Passed, Failed> {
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
fn a_failure_on_an_older_head_is_not_judged_against_the_current_one() -> Result<Passed, Failed> {
    let fixtures = Fixtures::new()?;
    let runs = [
        Ran::first(Head::Old, Workflow::Ci, Status::Failed),
        Ran::first(Head::New, Workflow::Ci, Status::Active),
        Ran::first(Head::New, Workflow::Mutants, Status::Active),
    ];
    Passed::equal(&fixtures.reconciled(Mergeable::Clean, &runs), &Plans::none())
}

#[test]
fn a_green_that_came_from_a_rerun_is_escalated_and_never_merged() -> Result<Passed, Failed> {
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
-> Result<Passed, Failed> {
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
fn both_gates_green_on_the_head_merge_it_or_update_it_when_behind() -> Result<Passed, Failed> {
    let fixtures = Fixtures::new()?;
    let runs =
        [Ran::first(Head::New, Workflow::Ci, Status::Passed), Ran::first(Head::New, Workflow::Mutants, Status::Passed)];
    let landed = Mergeable::every().into_iter().map(|merge| fixtures.reconciled(merge, &runs)).collect::<Vec<_>>();
    let expected = vec![
        Plan {
            merges: vec![fixtures.placed(Lane::One, Head::New, |pull, _branch, head| Merge { pull, head })],
            ..Plans::none()
        },
        Plan { updates: vec![Lane::One.number()], ..Plans::none() },
        Plans::escalated(fixtures.raised(Cause::Conflicting)),
    ];
    Passed::equal(&landed, &expected)
}

#[test]
fn a_green_pull_held_on_an_open_question_is_never_merged() -> Result<Passed, Failed> {
    let fixtures = Fixtures::new()?;
    let runs =
        [Ran::first(Head::New, Workflow::Ci, Status::Passed), Ran::first(Head::New, Workflow::Mutants, Status::Passed)];
    let observed = fixtures.observed(&[Opening { head: Head::New, merge: Mergeable::Clean }], &runs);
    let held = Observed { held: vec![Lane::One.number()], ..observed };
    Passed::equal(&held.reconciled(), &Plans::none())
}

#[test]
fn a_pull_behind_main_is_updated_at_once_and_its_doomed_head_gets_no_mutants_run_even_when_green()
-> Result<Passed, Failed> {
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
-> Result<Passed, Failed> {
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
-> Result<Passed, Failed> {
    let fixtures = Fixtures::new()?;
    let observed = fixtures.observed(&[], &[]);
    let stale = Observed { installed: Versioned::read(&Text::told(&fixtures.moved)), ..observed.clone() };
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
