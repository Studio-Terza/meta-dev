use std::collections::{BTreeMap, BTreeSet};

use console_ports::Shown;
use design_messages::{CallSpent, Millis, PullId, ToolSpent};
use file_ports::Location;
use newtype::{Newtype, Ours, Serialize, Wrapping};
use pipeline::Pipeline;
use transcript_ports::{MessageId, ModelName, SessionId, Spend, Trigger, Uuid, WorkingDirectory};

use super::activity::Activity;
use super::value::{Value, Worktrees};
use crate::cli::failure::Failure;
use crate::cli::outcome::Outcome;
use crate::cli::request::Encoded;
use crate::cli::request::ignored::Ignored;
use crate::cli::request::spec::Spec;
use crate::cli::{Axis, Count, Permille};
use invariants::Ignoring;

#[derive(Newtype, Serialize, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
struct Sum(i64);

#[derive(Ours, serde::Serialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Usage {
    fresh: Sum,
    written: Sum,
    read: Sum,
    output: Sum,
}

#[derive(Ours, serde::Serialize, Debug)]
struct Turn {
    session: SessionId,
    opening: Option<Uuid>,
    trigger: Option<Trigger>,
    values: Vec<ValueShare>,
    activities: Vec<ActivityTotal>,
    models: Vec<ModelName>,
    calls: Count,
    usage: Usage,
    wall: Option<Millis>,
    place: Option<WorkingDirectory>,
}

#[derive(Ours, serde::Serialize, Clone, Debug)]
struct ValueShare {
    value: Value,
    calls: Count,
    usage: Usage,
    wall: Sum,
}

#[derive(Ours, serde::Serialize, Clone, Debug)]
struct ValueTotal {
    value: Value,
    turns: Count,
    calls: Count,
    usage: Usage,
    wall: Sum,
}

#[derive(Ours, serde::Serialize, Clone, Debug)]
struct ModelTotal {
    model: ModelName,
    calls: Count,
    usage: Usage,
}

#[derive(Ours, serde::Serialize, Clone, Debug)]
struct TriggerTotal {
    trigger: Option<Trigger>,
    turns: Count,
    usage: Usage,
}

#[derive(Ours, serde::Serialize, Clone, Debug)]
struct ActivityTotal {
    activity: Activity,
    calls: Count,
    usage: Usage,
}

#[derive(Ours, serde::Serialize, Clone, Copy, Debug)]
struct Unclassified {
    calls_by_activity: Count,
    turns_by_trigger: Count,
}

impl Unclassified {
    const BY_TRIGGER: Permille = Permille::new(0);
    const BY_ACTIVITY: Permille = Permille::new(7);

    fn judged(self, turns: Count, calls: Count) -> Result<Outcome, Failure> {
        let shares = [
            (Axis::Trigger, Permille::of(self.turns_by_trigger, turns), Unclassified::BY_TRIGGER),
            (Axis::Activity, Permille::of(self.calls_by_activity, calls), Unclassified::BY_ACTIVITY),
        ];
        let over = shares.into_iter().find(|(_axis, measured, at_most)| measured > at_most);
        over.map_or(Ok(Outcome::Ledgered), |(axis, measured, at_most)| {
            Err(Failure::Unclassified { axis, measured, at_most })
        })
    }
}

#[derive(Ours, serde::Serialize, Debug)]
struct Totals {
    models: Vec<ModelTotal>,
    triggers: Vec<TriggerTotal>,
    activities: Vec<ActivityTotal>,
    headline: Vec<ValueTotal>,
    values: Vec<ValueTotal>,
    waste: Usage,
    forced: Usage,
    unclassified: Unclassified,
}

#[derive(Ours, serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Signal {
    Met,
    Missed,
}

#[derive(Ours, serde::Serialize, Clone, Copy, Debug)]
struct Bound<Measure> {
    measured: Measure,
    at_most: Measure,
    signal: Signal,
}

#[derive(Ours, serde::Serialize, Clone, Copy, Debug)]
struct PullCost {
    pull: PullId,
    turns: Bound<Count>,
    ci_runs: Bound<Count>,
}

#[derive(Ours, serde::Serialize, Debug)]
struct Targets {
    pulls: Vec<PullCost>,
    opus: Bound<Permille>,
    primary: Bound<Permille>,
    context_per_agent_turn: Sum,
}

#[derive(Ours, serde::Serialize, Debug)]
#[serde(rename_all = "snake_case")]
enum Row {
    Turn(Turn),
    Totals(Totals),
    Targets(Targets),
}

#[derive(Debug)]
struct Accounting<'call> {
    calls: &'call [CallSpent],
    worktrees: &'call Worktrees,
    specs: &'call [Spec],
    ran: &'call BTreeMap<PullId, Count>,
}

#[derive(Debug)]
struct Accounted {
    turns: Vec<Turn>,
    totals: Totals,
    targets: Targets,
    judged: Result<Outcome, Failure>,
}

#[derive(Clone, Debug)]
struct Charged<'call> {
    call: &'call CallSpent,
    activity: Activity,
    located: Option<Location>,
}

#[derive(Debug)]
struct Billed<'call> {
    call: &'call CallSpent,
    activity: Activity,
    value: Value,
    wall: Sum,
}

#[derive(Debug)]
pub struct Ledger {
    rows: Vec<Row>,
    judged: Result<Outcome, Failure>,
}

impl Ledger {
    pub fn of(
        calls: &[CallSpent],
        tools: &[ToolSpent],
        worktrees: &Worktrees,
        specs: &[Spec],
        ran: &BTreeMap<PullId, Count>,
    ) -> Ledger {
        let used: BTreeMap<&MessageId, Vec<&ToolSpent>> = tools.iter().fold(BTreeMap::new(), |mut used, tool| {
            used.entry(tool.message()).or_default().push(tool);
            used
        });
        let charged: Vec<Charged<'_>> = calls
            .iter()
            .map(|call| {
                let tooled = used.get(call.message()).map_or(&[][..], Vec::as_slice);
                let cwd = call.place().map_or_default(|place| Location::from(place.inner().as_str()));
                let located = tooled.iter().find_map(|tool| Activity::located(tool, &cwd));
                Charged { call, activity: Activity::of(tooled), located }
            })
            .collect();
        let turns = charged.chunk_by(|earlier, later| {
            earlier.call.session() == later.call.session() && earlier.call.opening() == later.call.opening()
        });
        Accounting { calls, worktrees, specs, ran }.run(turns.map(<[Charged<'_>]>::to_vec))
    }

    pub fn ended(self) -> Result<Outcome, Failure> {
        self.judged
    }

    pub fn shown(&self) -> Shown {
        Shown::said(format!("{}\n", Encoded::lines(&self.rows).read()))
    }
}

impl<'call> Pipeline for Accounting<'call> {
    type Unit = Vec<Charged<'call>>;
    type Parsed = Vec<Vec<Billed<'call>>>;
    type Measured = Accounted;
    type Act = Ledger;

    fn parsed(&self, turn: Vec<Charged<'call>>) -> Vec<Vec<Billed<'call>>> {
        vec![Billed::each(&turn, self.worktrees, self.specs)]
    }

    fn measured(&self, billed: Vec<Vec<Billed<'call>>>) -> Accounted {
        let turns: Vec<Turn> = billed.iter().filter_map(|turn| Turn::of(turn)).collect();
        let every: Vec<&Billed<'_>> = billed.iter().flatten().collect();
        let totals = Totals::of(self.calls, &turns, &every, self.specs);
        let judged = totals.unclassified.judged(Count::new(turns.len()), Count::new(self.calls.len()));
        let targets = Targets::of(&turns, &billed, self.ran);
        Accounted { turns, totals, targets, judged }
    }

    fn act(&self, accounted: Accounted) -> Ledger {
        let Accounted { turns, totals, targets, judged } = accounted;
        let closing = [Row::Totals(totals), Row::Targets(targets)];
        Ledger { rows: turns.into_iter().map(Row::Turn).chain(closing).collect(), judged }
    }
}

impl<'call> Billed<'call> {
    fn each(turn: &[Charged<'call>], worktrees: &Worktrees, specs: &[Spec]) -> Vec<Billed<'call>> {
        let trigger = turn.first().and_then(|first| first.call.trigger());
        let elapsed = |charged: &Charged<'_>| charged.call.elapsed().map_or(0, Millis::into_inner);
        let cwd = |charged: &Charged<'_>| charged.call.place().map(|place| Location::from(place.inner().as_str()));
        let own: Vec<Option<Location>> = turn
            .iter()
            .map(|each| {
                let branched = cwd(each).filter(|place| worktrees.branch(place, each.call.at()).is_some());
                each.located.clone().or(branched)
            })
            .collect();
        turn.iter()
            .enumerate()
            .map(|(index, each)| {
                let later = own.iter().skip(index).find_map(Option::as_ref);
                let earlier = || own.iter().take(index).rev().find_map(Option::as_ref);
                let place = later.or_else(earlier).cloned().or_else(|| cwd(each));
                let before = turn.iter().take(index).map(elapsed).max().unwrap_or_default();
                Billed {
                    call: each.call,
                    activity: each.activity.clone(),
                    value: worktrees.valued(place.as_ref(), each.call.at(), trigger, specs),
                    wall: Sum(elapsed(each).saturating_sub(before).max(0)),
                }
            })
            .collect()
    }

    fn waste(&self) -> Usage {
        match (self.value.wasted(), &self.activity) {
            (Some(_), _) | (None, Activity::Wait) => Usage::default().added(self.call),
            (None, _) => Usage::default(),
        }
    }
}

impl Turn {
    fn of(billed: &[Billed<'_>]) -> Option<Turn> {
        let first = billed.first()?.call;
        let mut models: Vec<ModelName> = billed.iter().map(|each| each.call.model().clone()).collect();
        models.sort();
        models.dedup();
        let activities = Totals::grouped(billed, |each| each.activity.clone())
            .into_iter()
            .map(|(activity, each)| ActivityTotal {
                activity,
                calls: Count::new(each.len()),
                usage: each.iter().map(|one| one.call).fold(Usage::default(), Usage::added),
            })
            .collect();
        let values = Totals::grouped(billed, |each| each.value.clone())
            .into_iter()
            .map(|(value, each)| ValueShare {
                value,
                calls: Count::new(each.len()),
                usage: each.iter().map(|one| one.call).fold(Usage::default(), Usage::added),
                wall: Sum(each.iter().map(|one| one.wall.0).fold(0, i64::saturating_add)),
            })
            .collect();
        Some(Turn {
            session: first.session().clone(),
            opening: first.opening().cloned(),
            trigger: first.trigger(),
            values,
            activities,
            models,
            calls: Count::new(billed.len()),
            usage: billed.iter().map(|each| each.call).fold(Usage::default(), Usage::added),
            wall: billed.iter().filter_map(|each| each.call.elapsed()).max(),
            place: billed.iter().rev().find_map(|each| each.call.place()).cloned(),
        })
    }
}

impl<Measure: Ord + Copy> Bound<Measure> {
    fn of(measured: Measure, at_most: Measure) -> Bound<Measure> {
        let signal = if measured <= at_most { Signal::Met } else { Signal::Missed };
        Bound { measured, at_most, signal }
    }
}

impl Bound<Permille> {
    fn share(part: Sum, whole: Sum, at_most: Permille) -> Bound<Permille> {
        let count = |sum: Sum| Count::new(usize::try_from(sum.0).ignoring(Ignored::Unsized).unwrap_or_default());
        Bound::of(Permille::of(count(part), count(whole)), at_most)
    }
}

impl Targets {
    const TURNS_PER_PULL: Count = Count::new(100);
    const CI_RUNS_PER_PULL: Count = Count::new(3);
    const OPUS: Permille = Permille::new(500);
    const PRIMARY: Permille = Permille::new(100);
    const OPUS_NAMED: &'static str = "opus";

    fn of(turns: &[Turn], billed: &[Vec<Billed<'_>>], ran: &BTreeMap<PullId, Count>) -> Targets {
        let primary: BTreeSet<&SessionId> =
            turns.iter().filter(|turn| turn.trigger == Some(Trigger::Owner)).map(|turn| &turn.session).collect();
        let every: Vec<&CallSpent> = billed.iter().flatten().map(|each| each.call).collect();
        let whole = Usage::tokens(every.iter().copied());
        let opus =
            Usage::tokens(every.iter().copied().filter(|call| call.model().inner().contains(Targets::OPUS_NAMED)));
        let led = Usage::tokens(every.iter().copied().filter(|call| primary.contains(call.session())));
        let agent: Vec<Sum> = billed
            .iter()
            .filter(|turn| {
                turn.first().is_some_and(|first| {
                    !primary.contains(first.call.session()) && first.call.trigger() != Some(Trigger::Spawned)
                })
            })
            .filter_map(|turn| {
                turn.iter().map(|each| Usage { output: Sum(0), ..Usage::default().added(each.call) }.total()).max()
            })
            .collect();
        let count = i64::try_from(agent.len()).ignoring(Ignored::Unsized).unwrap_or_default();
        let per_turn = Sum(agent
            .iter()
            .fold(0_i64, |sum, each| sum.saturating_add(each.0))
            .checked_div(count)
            .unwrap_or_default());
        let turned: BTreeMap<PullId, usize> = turns
            .iter()
            .flat_map(|turn| turn.values.iter().filter_map(|share| share.value.pull()).collect::<BTreeSet<PullId>>())
            .fold(BTreeMap::new(), |mut turned, pull| {
                *turned.entry(pull).or_default() += 1;
                turned
            });
        let pulls = turned
            .into_iter()
            .map(|(pull, taken)| {
                let ci_runs = ran.get(&pull).copied().unwrap_or(Count::new(0));
                PullCost {
                    pull,
                    turns: Bound::of(Count::new(taken), Targets::TURNS_PER_PULL),
                    ci_runs: Bound::of(ci_runs, Targets::CI_RUNS_PER_PULL),
                }
            })
            .collect();
        Targets {
            pulls,
            opus: Bound::share(opus, whole, Targets::OPUS),
            primary: Bound::share(led, whole, Targets::PRIMARY),
            context_per_agent_turn: per_turn,
        }
    }
}

impl Usage {
    fn total(self) -> Sum {
        Sum([self.fresh, self.written, self.read, self.output].iter().map(|each| each.0).fold(0, i64::saturating_add))
    }

    fn tokens<'call>(chosen: impl Iterator<Item = &'call CallSpent>) -> Sum {
        chosen.fold(Usage::default(), Usage::added).total()
    }

    fn added(self, call: &CallSpent) -> Usage {
        let plus = |sum: Sum, spend: Spend| Sum(sum.0.saturating_add(call.spent(spend).into_inner()));
        Usage {
            fresh: plus(self.fresh, Spend::Fresh),
            written: plus(self.written, Spend::Written),
            read: plus(self.read, Spend::Read),
            output: plus(self.output, Spend::Output),
        }
    }

    fn joined(self, other: Usage) -> Usage {
        Usage {
            fresh: Sum(self.fresh.0.saturating_add(other.fresh.0)),
            written: Sum(self.written.0.saturating_add(other.written.0)),
            read: Sum(self.read.0.saturating_add(other.read.0)),
            output: Sum(self.output.0.saturating_add(other.output.0)),
        }
    }
}

impl Totals {
    fn of(calls: &[CallSpent], turns: &[Turn], billed: &[&Billed<'_>], specs: &[Spec]) -> Totals {
        let models = Totals::grouped(calls, CallSpent::model).into_iter().map(|(model, each)| ModelTotal {
            model: model.clone(),
            calls: Count::new(each.len()),
            usage: each.into_iter().fold(Usage::default(), Usage::added),
        });
        let triggers = Totals::grouped(turns, |turn| turn.trigger).into_iter().map(|(trigger, each)| TriggerTotal {
            trigger,
            turns: Count::new(each.len()),
            usage: each.into_iter().map(|turn| turn.usage).fold(Usage::default(), Usage::joined),
        });
        let shares: Vec<&ActivityTotal> = turns.iter().flat_map(|turn| turn.activities.iter()).collect();
        let activities: Vec<ActivityTotal> = Totals::grouped(&shares, |share| share.activity.clone())
            .into_iter()
            .map(|(activity, each)| ActivityTotal {
                activity,
                calls: Count::new(each.iter().map(|share| share.calls.into_inner()).sum()),
                usage: each.iter().map(|share| share.usage).fold(Usage::default(), Usage::joined),
            })
            .collect();
        let parts: Vec<&ValueShare> = turns.iter().flat_map(|turn| turn.values.iter()).collect();
        let values: Vec<ValueTotal> = Totals::grouped(&parts, |share| share.value.clone())
            .into_iter()
            .map(|(value, each)| ValueTotal {
                value,
                turns: Count::new(each.len()),
                calls: Count::new(each.iter().map(|share| share.calls.into_inner()).sum()),
                usage: each.iter().map(|share| share.usage).fold(Usage::default(), Usage::joined),
                wall: Sum(each.iter().map(|share| share.wall.0).fold(0, i64::saturating_add)),
            })
            .collect();
        let headline = values.iter().filter(|total| total.value.closed(specs).is_some()).cloned().collect();
        let unclassified = Unclassified {
            calls_by_activity: Count::new(
                activities
                    .iter()
                    .filter(|total| matches!(total.activity, Activity::Unclassified(_)))
                    .map(|total| total.calls.into_inner())
                    .sum(),
            ),
            turns_by_trigger: Count::new(
                turns.iter().filter(|turn| matches!(turn.trigger, Some(Trigger::Unclassified) | None)).count(),
            ),
        };
        Totals {
            models: models.collect(),
            triggers: triggers.collect(),
            activities,
            headline,
            values,
            waste: billed.iter().map(|each| each.waste()).fold(Usage::default(), Usage::joined),
            forced: turns
                .iter()
                .filter(|turn| matches!(turn.trigger, Some(Trigger::HookBlock | Trigger::Tick)))
                .map(|turn| turn.usage)
                .fold(Usage::default(), Usage::joined),
            unclassified,
        }
    }

    fn grouped<'rows, Row, Key: Ord>(
        rows: &'rows [Row],
        key: impl Fn(&'rows Row) -> Key,
    ) -> BTreeMap<Key, Vec<&'rows Row>> {
        rows.iter().fold(BTreeMap::new(), |mut grouped, row| {
            grouped.entry(key(row)).or_insert_with(Vec::new).push(row);
            grouped
        })
    }
}
