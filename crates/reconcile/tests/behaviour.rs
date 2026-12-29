use std::num::{NonZeroU32, NonZeroU64};
use std::process::ExitCode;

use file_ports::Location;
use gh_ports::{CommitSha, PullNumber, Repository, RunId, RunStatus as Status, Workflow};
use git_ports::{Branch, Checkout, Tip};
use newtype::Newtype;
use reconcile::{Attempt, Build, Cause, Landed, Landings, Mergeable, Pull, Run, Runs, Step, Tried};
use test_failure::{Drawn, Failed, Passed};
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
struct Ran {
    lane: Lane,
    head: Head,
    workflow: Workflow,
    status: Status,
    tried: Tried,
}

#[derive(Debug)]
struct Fixtures {
    heads: [CommitSha; 3],
    main: CommitSha,
    branches: [Branch; 2],
}

impl Lane {
    fn number(self) -> PullNumber {
        PullNumber::new(match self {
            Lane::One => NonZeroU32::MIN,
            Lane::Two => NonZeroU32::MIN.saturating_add(1),
        })
    }
}

impl Ran {
    fn first(head: Head, workflow: Workflow, status: Status) -> Ran {
        Ran { lane: Lane::One, head, workflow, status, tried: Tried::new(NonZeroU32::MIN) }
    }

    fn rerun(self) -> Ran {
        Ran { tried: Tried::new(NonZeroU32::MIN.saturating_add(1)), ..self }
    }

    fn any() -> Drawn<Ran> {
        Drawn::of((
            Drawn::chosen(Lane::VARIANTS.to_vec()),
            Drawn::chosen(Head::VARIANTS.to_vec()),
            Drawn::chosen(Workflow::VARIANTS.to_vec()),
            Drawn::chosen(Status::VARIANTS.to_vec()),
            Drawn::chosen([NonZeroU32::MIN, NonZeroU32::MIN.saturating_add(1)].map(Tried::new).to_vec()),
        ))
        .mapped(|(lane, head, workflow, status, tried)| Ran { lane, head, workflow, status, tried })
    }
}

impl Fixtures {
    fn new() -> Result<Fixtures, Failed> {
        let sha = |spelled: String| -> Result<CommitSha, Failed> { Ok(spelled.parse::<CommitSha>()?) };
        let branch = |named: &str| Branch::try_from(named.to_owned());
        Ok(Fixtures {
            heads: [sha(format!("d{:039x}", 1_u8))?, sha(format!("d{:039x}", 2_u8))?, sha(format!("d{:039x}", 3_u8))?],
            main: sha(format!("a{:039x}", 1_u8))?,
            branches: [branch("graph/one")?, branch("graph/two")?],
        })
    }

    fn tip(&self, lane: Lane, head: Head) -> Tip {
        let [one, two] = &self.branches;
        let [old, new, other] = self.heads;
        let branch = match lane {
            Lane::One => one,
            Lane::Two => two,
        };
        let sha = match head {
            Head::Old => old,
            Head::New => new,
            Head::Other => other,
        };
        Tip::new(branch.clone(), sha)
    }

    fn pull(&self, merge: Mergeable) -> Pull {
        Pull::new(self.tip(Lane::One, Head::New), merge)
    }

    fn runs(&self, ran: &[Ran]) -> Runs {
        let ids = (1..).filter_map(NonZeroU64::new).map(RunId::new);
        let run = |(id, seeded): (RunId, &Ran)| {
            let attempt = Attempt::new(seeded.tried, seeded.status);
            Run::new(id, self.tip(seeded.lane, seeded.head), seeded.workflow, attempt)
        };
        ids.zip(ran).map(run).collect()
    }

    fn step(&self, merge: Mergeable, ran: &[Ran]) -> Step {
        self.runs(ran).step(&self.pull(merge))
    }

    fn superseded(&self, ran: &[Ran]) -> Vec<RunId> {
        self.runs(ran).superseded(&self.pull(Mergeable::Clean)).collect()
    }

    fn checkout(&self, lane: Lane, head: Head) -> Checkout {
        Checkout::new(Location::from("wt-one"), self.tip(lane, head))
    }
}

test_failure::round_trips! {
    spelled CommitSha => "[0-9a-f]{40}";
    spelled Repository => "[A-Za-z0-9_-]{1,8}/[A-Za-z0-9_-]{1,8}(\\.[A-Za-z0-9_-]{1,4}){0,2}";
    spelled Branch => "[a-z0-9][a-z0-9-]{0,8}(/[a-z0-9][a-z0-9-]{0,8}){1,3}";
}

#[test]
fn a_step_once_taken_is_not_asked_for_again_and_no_run_is_cancelled_twice() -> Result<ExitCode, Failed> {
    let cases = Drawn::of((Drawn::chosen(Mergeable::VARIANTS.to_vec()), Ran::any().many(0..8)));
    Passed::always(&cases, |(merge, ran)| {
        let fixtures = Fixtures::new()?;
        let step = fixtures.step(merge, &ran);
        let mutants = Ran::first(Head::New, Workflow::Mutants, Status::Active);
        let dispatched: Vec<Ran> = ran.iter().copied().chain([mutants]).collect();
        let again = match step {
            Step::Wait | Step::Merge => Step::Wait,
            Step::Update => fixtures.step(Mergeable::Clean, &ran),
            Step::Dispatch => fixtures.step(merge, &dispatched),
            Step::Escalate(_) => step.raised(),
        };
        let stale = |seeded: &Ran| {
            seeded.lane == Lane::One
                && seeded.head != Head::New
                && seeded.workflow != Workflow::Other
                && seeded.status == Status::Active
        };
        let cancelled: Vec<Ran> = ran
            .iter()
            .map(|seeded| if stale(seeded) { Ran { status: Status::Cancelled, ..*seeded } } else { *seeded })
            .collect();
        Passed::all([
            Passed::equal(&(step == again && step != Step::Wait), &false),
            Passed::equal(&fixtures.superseded(&ran).len(), &ran.iter().filter(|seeded| stale(seeded)).count()),
            Passed::equal(&fixtures.superseded(&cancelled), &Vec::new()),
        ])
    })
}

#[test]
fn a_head_gets_one_mutants_run_once_its_ci_is_green_though_an_older_head_had_one_and_none_before()
-> Result<ExitCode, Failed> {
    let fixtures = Fixtures::new()?;
    let older = Ran::first(Head::Old, Workflow::Mutants, Status::Passed);
    let judged = [Status::Active, Status::Failed, Status::Passed].map(|status| {
        let runs = [older, Ran::first(Head::New, Workflow::Ci, status)];
        fixtures.step(Mergeable::Clean, &runs)
    });
    Passed::equal(&judged, &[Step::Wait, Step::Wait, Step::Dispatch])
}

#[test]
fn a_run_on_a_superseded_head_is_cancelled_and_the_current_head_gets_its_own_once_its_ci_is_green()
-> Result<ExitCode, Failed> {
    let fixtures = Fixtures::new()?;
    let stale = Ran::first(Head::Old, Workflow::Mutants, Status::Active);
    let elsewhere = Ran { lane: Lane::Two, ..stale };
    let running = [stale, elsewhere, Ran::first(Head::New, Workflow::Ci, Status::Active)];
    let green = [stale, elsewhere, Ran::first(Head::New, Workflow::Ci, Status::Passed)];
    let cancelled = vec![RunId::new(NonZeroU64::MIN)];
    Passed::equal(
        &[&running, &green].map(|ran| (fixtures.superseded(ran), fixtures.step(Mergeable::Clean, ran))),
        &[(cancelled.clone(), Step::Wait), (cancelled, Step::Dispatch)],
    )
}

#[test]
fn a_pull_held_on_an_open_question_gets_no_mutants_run_and_no_merge_but_is_still_updated_and_escalated()
-> Result<ExitCode, Failed> {
    let conflicting = Step::Escalate(Cause::Conflicting);
    let steps = [Step::Wait, Step::Dispatch, Step::Merge, Step::Update, conflicting];
    Passed::equal(&steps.map(Step::held), &[Step::Wait, Step::Wait, Step::Wait, Step::Update, conflicting])
}

#[test]
fn a_pull_already_escalated_is_not_raised_again_and_its_other_steps_go_on() -> Result<ExitCode, Failed> {
    let conflicting = Step::Escalate(Cause::Conflicting);
    let steps = [conflicting, Step::Wait, Step::Dispatch, Step::Merge, Step::Update];
    Passed::equal(&steps.map(Step::raised), &[Step::Wait, Step::Wait, Step::Dispatch, Step::Merge, Step::Update])
}

#[test]
fn a_green_pull_conflicting_with_main_is_escalated_and_gets_no_mutants_run() -> Result<ExitCode, Failed> {
    let runs = [Ran::first(Head::New, Workflow::Ci, Status::Passed)];
    let step = Fixtures::new()?.step(Mergeable::Conflicting, &runs);
    Passed::equal(&step, &Step::Escalate(Cause::Conflicting))
}

#[test]
fn a_mutants_run_already_on_the_head_is_never_started_twice() -> Result<ExitCode, Failed> {
    let runs =
        [Ran::first(Head::New, Workflow::Mutants, Status::Active), Ran::first(Head::New, Workflow::Ci, Status::Passed)];
    Passed::equal(&Fixtures::new()?.step(Mergeable::Clean, &runs), &Step::Wait)
}

#[test]
fn green_on_an_older_head_merges_nothing_whatever_was_reported_done() -> Result<ExitCode, Failed> {
    let runs = [
        Ran::first(Head::Old, Workflow::Mutants, Status::Passed),
        Ran::first(Head::Old, Workflow::Ci, Status::Passed),
        Ran::first(Head::New, Workflow::Ci, Status::Active),
        Ran::first(Head::New, Workflow::Mutants, Status::Active),
    ];
    Passed::equal(&Fixtures::new()?.step(Mergeable::Clean, &runs), &Step::Wait)
}

#[test]
fn a_failure_on_an_older_head_is_not_judged_against_the_current_one() -> Result<ExitCode, Failed> {
    let runs = [
        Ran::first(Head::Old, Workflow::Ci, Status::Failed),
        Ran::first(Head::New, Workflow::Ci, Status::Active),
        Ran::first(Head::New, Workflow::Mutants, Status::Active),
    ];
    Passed::equal(&Fixtures::new()?.step(Mergeable::Clean, &runs), &Step::Wait)
}

#[test]
fn a_green_that_came_from_a_rerun_and_a_cancelled_gate_are_escalated_and_never_merged() -> Result<ExitCode, Failed> {
    let fixtures = Fixtures::new()?;
    let green = Ran::first(Head::New, Workflow::Ci, Status::Passed);
    let rerun = [green.rerun(), Ran::first(Head::New, Workflow::Mutants, Status::Passed)];
    let cancelled = [green, Ran::first(Head::New, Workflow::Mutants, Status::Cancelled)];
    Passed::equal(
        &[rerun, cancelled].map(|runs| fixtures.step(Mergeable::Clean, &runs)),
        &[Step::Escalate(Cause::Rerun(Workflow::Ci)), Step::Escalate(Cause::Cancelled(Workflow::Mutants))],
    )
}

#[test]
fn a_failure_is_left_to_its_worker_until_the_previous_head_failed_too() -> Result<ExitCode, Failed> {
    let fixtures = Fixtures::new()?;
    let failed = |head| Ran::first(head, Workflow::Ci, Status::Failed);
    let waiting = Ran::first(Head::New, Workflow::Mutants, Status::Active);
    let elsewhere = Ran { lane: Lane::Two, ..failed(Head::Old) };
    let mended = Ran::first(Head::Other, Workflow::Ci, Status::Passed);
    let judged = [
        fixtures.step(Mergeable::Clean, &[failed(Head::New), waiting]),
        fixtures.step(Mergeable::Clean, &[failed(Head::New), failed(Head::Other), waiting]),
        fixtures.step(Mergeable::Clean, &[elsewhere, failed(Head::New), waiting]),
        fixtures.step(Mergeable::Clean, &[failed(Head::Old), mended, failed(Head::New), waiting]),
        fixtures.step(Mergeable::Clean, &[failed(Head::Old), failed(Head::New), waiting]),
    ];
    let repeated = Step::Escalate(Cause::Repeated(Workflow::Ci));
    Passed::equal(&judged, &[Step::Wait, Step::Wait, Step::Wait, Step::Wait, repeated])
}

#[test]
fn both_gates_green_on_the_head_merge_it_or_update_it_when_behind() -> Result<ExitCode, Failed> {
    let fixtures = Fixtures::new()?;
    let runs =
        [Ran::first(Head::New, Workflow::Ci, Status::Passed), Ran::first(Head::New, Workflow::Mutants, Status::Passed)];
    let merges = [Mergeable::Clean, Mergeable::Behind, Mergeable::Conflicting];
    Passed::equal(
        &merges.map(|merge| fixtures.step(merge, &runs)),
        &[Step::Merge, Step::Update, Step::Escalate(Cause::Conflicting)],
    )
}

#[test]
fn a_pull_behind_main_is_updated_at_once_and_its_doomed_head_gets_no_mutants_run_even_when_green()
-> Result<ExitCode, Failed> {
    let fixtures = Fixtures::new()?;
    let judged = [Status::Failed, Status::Passed]
        .map(|status| fixtures.step(Mergeable::Behind, &[Ran::first(Head::New, Workflow::Ci, status)]));
    Passed::equal(&judged, &[Step::Update, Step::Update])
}

#[test]
fn a_checkout_at_its_merged_head_is_released_but_one_at_another_head_or_with_an_open_pull_on_its_branch_is_kept()
-> Result<ExitCode, Failed> {
    let fixtures = Fixtures::new()?;
    let landings: Landings = [Lane::One, Lane::Two]
        .map(|lane| Landed::new(lane.number(), fixtures.tip(lane, Head::New)))
        .into_iter()
        .collect();
    let reopened = [fixtures.tip(Lane::One, Head::Other)];
    let released = |lane, head, open: &[Tip]| landings.released(&fixtures.checkout(lane, head), open);
    Passed::equal(
        &[
            released(Lane::One, Head::New, &[]),
            released(Lane::Two, Head::New, &[]),
            released(Lane::One, Head::Old, &[]),
            released(Lane::One, Head::New, &reopened),
            released(Lane::Two, Head::New, &reopened),
        ],
        &[Some(Lane::One.number()), Some(Lane::Two.number()), None, None, Some(Lane::Two.number())],
    )
}

#[test]
fn main_ahead_of_the_installed_binary_or_an_unversioned_install_installs_main_and_an_unseen_main_installs_nothing()
-> Result<ExitCode, Failed> {
    let fixtures = Fixtures::new()?;
    let [moved, ..] = fixtures.heads;
    let main = Some(fixtures.main);
    let installs = [
        Build::from(fixtures.main).install(main),
        Build::from(moved).install(main),
        Build::default().install(main),
        Build::from(moved).install(None),
    ];
    Passed::equal(&installs, &[None, main, main, None])
}
