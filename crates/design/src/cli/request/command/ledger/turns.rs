use std::collections::{BTreeMap, BTreeSet};

use console_ports::Shown;
use design_messages::{CallSpent, Millis, PullId, ToolSpent};
use file_ports::Location;
use json_derive::Ours;
use newtype::{Newtype, Wrapping};
use newtype_derive::{Newtype, Serialize};
use pipeline::{Measure, Pipeline};
use transcript_ports::{MessageId, ModelName, SessionId, Spend, Trigger, Uuid, WorkingDirectory};

use super::activity::Activity;
use super::value::{Featured, Laned, Value, Worktrees};
use crate::cli::failure::Failure;
use crate::cli::outcome::Outcome;
use crate::cli::request::Encoded;
use crate::cli::request::ignored::Ignored;
use crate::cli::request::spec::Spec;
use crate::cli::{Axis, Count, Permille};
use invariants::Ignoring;

pipeline::measured! {
    #[derive(Newtype, Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
    struct Sum(i64);
}

pipeline::measured! {
    #[derive(Ours, serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
    struct Usage {
        fresh: Sum,
        written: Sum,
        read: Sum,
        output: Sum,
    }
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

#[derive(Clone, Copy, Debug)]
struct FeaturePart<'total> {
    feature: &'total Featured,
    total: &'total ValueTotal,
}

#[derive(Ours, serde::Serialize, Clone, Debug)]
struct FeatureTotal {
    details: Vec<Laned>,
    pulls: Vec<PullId>,
    turns: Count,
    calls: Count,
    usage: Usage,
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

#[derive(Clone, Copy, Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Budget {
    unclassified: Unnamed,
    targets: Aimed,
}

#[derive(Clone, Copy, Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Unnamed {
    by_trigger: Permille,
    by_activity: Permille,
}

#[derive(Clone, Copy, Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Aimed {
    turns_per_pull: Count,
    ci_runs_per_pull: Count,
    opus: Permille,
    primary: Permille,
}

impl Unclassified {
    fn judged(self, turns: Count, calls: Count, most: Unnamed) -> Result<Outcome, Failure> {
        let shares = [
            (Axis::Trigger, Permille::of(self.turns_by_trigger, turns), most.by_trigger),
            (Axis::Activity, Permille::of(self.calls_by_activity, calls), most.by_activity),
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
    features: Vec<FeatureTotal>,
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
    budget: Budget,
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
        budget: Budget,
        calls: &[CallSpent],
        tools: &[ToolSpent],
        worktrees: &Worktrees,
        specs: &[Spec],
        ran: &BTreeMap<PullId, Count>,
    ) -> Ledger {
        let used: BTreeMap<&MessageId, Vec<&ToolSpent>> = Totals::grouped(tools, ToolSpent::message);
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
        Accounting { budget, calls, worktrees, specs, ran }.run(turns.map(<[Charged<'_>]>::to_vec))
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
        let Budget { unclassified, targets: aimed } = self.budget;
        let judged = totals.unclassified.judged(Count::new(turns.len()), Count::new(self.calls.len()), unclassified);
        let targets = Targets::of(&turns, &billed, self.ran, aimed);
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
        let elapsed = |charged: &Charged<'_>| charged.call.elapsed().map_or(0, |millis| *millis.inner());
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
            (Some(_), _) | (None, Activity::Wait) => Usage::of(self.call),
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
                usage: Usage::total(each.iter().map(|one| Usage::of(one.call))),
            })
            .collect();
        let values = Totals::grouped(billed, |each| each.value.clone())
            .into_iter()
            .map(|(value, each)| ValueShare {
                value,
                calls: Count::new(each.len()),
                usage: Usage::total(each.iter().map(|one| Usage::of(one.call))),
                wall: Sum::total(each.iter().map(|one| one.wall)),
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
            usage: Usage::total(billed.iter().map(|each| Usage::of(each.call))),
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
    const OPUS_NAMED: &'static str = "opus";

    fn of(turns: &[Turn], billed: &[Vec<Billed<'_>>], ran: &BTreeMap<PullId, Count>, aimed: Aimed) -> Targets {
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
            .filter_map(|turn| turn.iter().map(|each| Usage { output: Sum(0), ..Usage::of(each.call) }.summed()).max())
            .collect();
        let count = i64::try_from(agent.len()).ignoring(Ignored::Unsized).unwrap_or_default();
        let per_turn = Sum(Sum::total(agent.iter().copied()).0.checked_div(count).unwrap_or_default());
        let turned: BTreeMap<PullId, Count> = BTreeMap::total(turns.iter().flat_map(|turn| {
            let pulls: BTreeSet<PullId> = turn.values.iter().filter_map(|share| share.value.pull()).collect();
            pulls.into_iter().map(|pull| BTreeMap::from([(pull, Count::new(1))]))
        }));
        let pulls = turned
            .into_iter()
            .map(|(pull, taken)| {
                let ci_runs = ran.get(&pull).copied().unwrap_or(Count::new(0));
                PullCost {
                    pull,
                    turns: Bound::of(taken, aimed.turns_per_pull),
                    ci_runs: Bound::of(ci_runs, aimed.ci_runs_per_pull),
                }
            })
            .collect();
        Targets {
            pulls,
            opus: Bound::share(opus, whole, aimed.opus),
            primary: Bound::share(led, whole, aimed.primary),
            context_per_agent_turn: per_turn,
        }
    }
}

impl Usage {
    fn summed(self) -> Sum {
        Sum::total([self.fresh, self.written, self.read, self.output])
    }

    fn tokens<'call>(chosen: impl Iterator<Item = &'call CallSpent>) -> Sum {
        Usage::total(chosen.map(Usage::of)).summed()
    }

    fn of(call: &CallSpent) -> Usage {
        let spent = |spend: Spend| Sum(*call.spent(spend).inner());
        Usage {
            fresh: spent(Spend::Fresh),
            written: spent(Spend::Written),
            read: spent(Spend::Read),
            output: spent(Spend::Output),
        }
    }
}

impl Totals {
    fn of(calls: &[CallSpent], turns: &[Turn], billed: &[&Billed<'_>], specs: &[Spec]) -> Totals {
        let models = Totals::grouped(calls, CallSpent::model).into_iter().map(|(model, each)| ModelTotal {
            model: model.clone(),
            calls: Count::new(each.len()),
            usage: Usage::total(each.into_iter().map(Usage::of)),
        });
        let triggers = Totals::grouped(turns, |turn| turn.trigger).into_iter().map(|(trigger, each)| TriggerTotal {
            trigger,
            turns: Count::new(each.len()),
            usage: Usage::total(each.into_iter().map(|turn| turn.usage)),
        });
        let shares: Vec<&ActivityTotal> = turns.iter().flat_map(|turn| turn.activities.iter()).collect();
        let activities: Vec<ActivityTotal> = Totals::grouped(&shares, |share| share.activity.clone())
            .into_iter()
            .map(|(activity, each)| ActivityTotal {
                activity,
                calls: Count::new(each.iter().map(|share| *share.calls.inner()).sum()),
                usage: Usage::total(each.iter().map(|share| share.usage)),
            })
            .collect();
        let parts: Vec<&ValueShare> = turns.iter().flat_map(|turn| turn.values.iter()).collect();
        let values: Vec<ValueTotal> = Totals::grouped(&parts, |share| share.value.clone())
            .into_iter()
            .map(|(value, each)| ValueTotal {
                value,
                turns: Count::new(each.len()),
                calls: Count::new(each.iter().map(|share| *share.calls.inner()).sum()),
                usage: Usage::total(each.iter().map(|share| share.usage)),
                wall: Sum::total(each.iter().map(|share| share.wall)),
            })
            .collect();
        let headline = values.iter().filter(|total| total.value.closed(specs).is_some()).cloned().collect();
        let pulled: Vec<FeaturePart<'_>> = values
            .iter()
            .filter_map(|total| total.value.featured().map(|feature| FeaturePart { feature, total }))
            .collect();
        let features = Totals::grouped(&pulled, |part| part.feature.details().to_vec())
            .into_iter()
            .map(|(details, cited)| FeatureTotal {
                details,
                pulls: cited.iter().map(|part| part.feature.pull()).collect(),
                turns: Count::new(cited.iter().map(|part| *part.total.turns.inner()).sum()),
                calls: Count::new(cited.iter().map(|part| *part.total.calls.inner()).sum()),
                usage: Usage::total(cited.iter().map(|part| part.total.usage)),
            })
            .collect();
        let unclassified = Unclassified {
            calls_by_activity: Count::new(
                activities
                    .iter()
                    .filter(|total| matches!(total.activity, Activity::Unclassified(_)))
                    .map(|total| *total.calls.inner())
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
            features,
            values,
            waste: Usage::total(billed.iter().map(|each| each.waste())),
            forced: Usage::total(
                turns
                    .iter()
                    .filter(|turn| matches!(turn.trigger, Some(Trigger::HookBlock | Trigger::Tick)))
                    .map(|turn| turn.usage),
            ),
            unclassified,
        }
    }

    fn grouped<'rows, Row, Key: Ord>(
        rows: &'rows [Row],
        key: impl Fn(&'rows Row) -> Key,
    ) -> BTreeMap<Key, Vec<&'rows Row>> {
        BTreeMap::total(rows.iter().map(|row| BTreeMap::from([(key(row), vec![row])])))
    }
}
