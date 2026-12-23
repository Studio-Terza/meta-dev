use std::collections::{BTreeMap, BTreeSet};

use claude_ports::Model;
use console_ports::Shown;
use design_messages::{CallSpent, Millis, PullId, ToolSpent};
use file_ports::{Joint, Location, Text};
use json_derive::Ours;
use newtype_derive::Measure;
use number_ports::{Count, Permille};
use pipeline::{Measure, Pipeline};
use toml_derive::Configured;
use toml_ports::Configured;
use transcript_ports::{MessageId, ModelName, SessionId, Trigger, Uuid, WorkingDirectory};

use super::activity::Activity;
use super::value::{Featured, Laned, Value, Worktrees};
use crate::cli::Axis;
use crate::cli::failure::Failure;
use crate::cli::outcome::Outcome;
use crate::cli::request::Encoded;
use crate::cli::request::spec::Spec;

#[derive(Measure, Ours, serde::Serialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Usage {
    fresh: Count,
    written: Count,
    read: Count,
    output: Count,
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
    wall: Millis,
}

#[derive(Ours, serde::Serialize, Clone, Debug)]
struct ValueTotal {
    value: Value,
    turns: Count,
    calls: Count,
    usage: Usage,
    wall: Millis,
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

#[derive(Configured, serde::Deserialize, Clone, Copy, Debug)]
#[configured("bars.toml")]
struct Bars {
    turns_per_pull: Count,
    ci_runs_per_pull: Count,
    opus: Permille,
    primary: Permille,
    untriggered: Permille,
    unclassed: Permille,
}

impl Unclassified {
    fn judged(self, turns: Count, calls: Count, bars: Bars) -> Result<Outcome, Failure> {
        let shares = [
            (Axis::Trigger, Permille::of(self.turns_by_trigger, turns), bars.untriggered),
            (Axis::Activity, Permille::of(self.calls_by_activity, calls), bars.unclassed),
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
    context_per_agent_turn: Count,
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
    bars: Bars,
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
    wall: Millis,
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
    ) -> Result<Ledger, Failure> {
        let bars = Bars::configured().map_err(Failure::Unconfigured)?;
        let used: BTreeMap<&MessageId, Vec<&ToolSpent>> =
            Totals::grouped(tools, |tool| tool.made(|message, _name, _target| message));
        let charged: Vec<Charged<'_>> = calls
            .iter()
            .map(|call| {
                let found = call.made(|message, _session, _at, _model| used.get(message));
                let tooled = found.map_or(&[][..], Vec::as_slice);
                let at = |place: &WorkingDirectory| Location::from(&Text::told(place));
                let cwd = call.placed(|place, _opening, _trigger, _elapsed| place.map_or_default(at));
                let located = tooled.iter().find_map(|tool| Activity::located(tool, &cwd));
                Charged { call, activity: Activity::of(tooled), located }
            })
            .collect();
        let session = |charge: &Charged<'_>| charge.call.made(|_message, held, _at, _model| held.clone());
        let opening = |charge: &Charged<'_>| charge.call.placed(|_place, held, _trigger, _elapsed| held.cloned());
        let turns =
            charged.chunk_by(|earlier, later| session(earlier) == session(later) && opening(earlier) == opening(later));
        Ok(Accounting { calls, worktrees, specs, ran, bars }.run(turns.map(<[Charged<'_>]>::to_vec)))
    }

    pub fn made<Held>(self, built: impl FnOnce(Result<Outcome, Failure>) -> Held) -> Held {
        built(self.judged)
    }

    pub fn shown(&self) -> Shown {
        self.rows.iter().collect::<Encoded>().shown(Joint::Lines)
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
        let judged = totals.unclassified.judged(Count::of(&turns), Count::of(self.calls), self.bars);
        let targets = Targets::of(&turns, &billed, self.ran, self.bars);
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
        let trigger = turn.first().and_then(|first| first.call.placed(|_place, _opening, trigger, _elapsed| trigger));
        let elapsed = |charged: &Charged<'_>| {
            charged.call.placed(|_place, _opening, _trigger, elapsed| elapsed.unwrap_or_default())
        };
        let cwd = |charged: &Charged<'_>| {
            charged.call.placed(|place, _opening, _trigger, _elapsed| place.map(|at| Location::from(&Text::told(at))))
        };
        let at = |charged: &Charged<'call>| charged.call.made(|_message, _session, at, _model| at);
        let own: Vec<Option<Location>> = turn
            .iter()
            .map(|each| {
                let branched = cwd(each).filter(|place| worktrees.branch(place, at(each)).is_some());
                each.located.clone().or(branched)
            })
            .collect();
        turn.iter()
            .enumerate()
            .map(|(index, each)| {
                let later = own.iter().skip(index).find_map(Option::as_ref);
                let earlier = || own.iter().take(index).rev().find_map(Option::as_ref);
                let place = later.or_else(earlier).cloned().or_else(|| cwd(each));
                let before: Vec<Millis> = turn.iter().take(index).map(elapsed).collect();
                Billed {
                    call: each.call,
                    activity: each.activity.clone(),
                    value: worktrees.valued(place.as_ref(), at(each), trigger, specs),
                    wall: elapsed(each).after(&before),
                }
            })
            .collect()
    }

    fn waste(&self) -> Usage {
        match (&self.value, &self.activity) {
            (Value::Overhead | Value::OwnGoal(_), _) | (_, Activity::Wait) => Usage::of(self.call),
            (Value::Feature(_) | Value::Unpulled(_) | Value::Discussion, _) => Usage::default(),
        }
    }
}

impl Turn {
    fn of(billed: &[Billed<'_>]) -> Option<Turn> {
        let first = billed.first()?.call;
        let mut models: Vec<ModelName> =
            billed.iter().map(|each| each.call.made(|_message, _session, _at, model| model.clone())).collect();
        models.sort();
        models.dedup();
        let activities = Totals::grouped(billed, |each| each.activity.clone())
            .into_iter()
            .map(|(activity, each)| ActivityTotal {
                activity,
                calls: Count::of(&each),
                usage: Usage::total(each.iter().map(|one| Usage::of(one.call))),
            })
            .collect();
        let values = Totals::grouped(billed, |each| each.value.clone())
            .into_iter()
            .map(|(value, each)| ValueShare {
                value,
                calls: Count::of(&each),
                usage: Usage::total(each.iter().map(|one| Usage::of(one.call))),
                wall: Millis::total(each.iter().map(|one| one.wall)),
            })
            .collect();
        let elapsed = |each: &Billed<'_>| each.call.placed(|_place, _opening, _trigger, elapsed| elapsed);
        let placed = |each: &Billed<'_>| each.call.placed(|place, _opening, _trigger, _elapsed| place.cloned());
        Some(Turn {
            session: first.made(|_message, session, _at, _model| session.clone()),
            opening: first.placed(|_place, opening, _trigger, _elapsed| opening.cloned()),
            trigger: first.placed(|_place, _opening, trigger, _elapsed| trigger),
            values,
            activities,
            models,
            calls: Count::of(billed),
            usage: Usage::total(billed.iter().map(|each| Usage::of(each.call))),
            wall: billed.iter().filter_map(elapsed).max(),
            place: billed.iter().rev().find_map(placed),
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
    fn share(part: Usage, whole: Usage, at_most: Permille) -> Bound<Permille> {
        Bound::of(part.whole(|own| whole.whole(|every| Permille::of(own, every))), at_most)
    }
}

impl Targets {
    fn of(turns: &[Turn], billed: &[Vec<Billed<'_>>], ran: &BTreeMap<PullId, Count>, bars: Bars) -> Targets {
        let primary: BTreeSet<&SessionId> =
            turns.iter().filter(|turn| turn.trigger == Some(Trigger::Owner)).map(|turn| &turn.session).collect();
        let every: Vec<&CallSpent> = billed.iter().flatten().map(|each| each.call).collect();
        let whole = Usage::spent(every.iter().copied());
        let family = Model::Opus.to_string();
        let named =
            |call: &CallSpent| call.made(|_message, _session, _at, model| model.to_string().contains(family.as_str()));
        let led = |call: &CallSpent| call.made(|_message, session, _at, _model| primary.contains(session));
        let opus = Usage::spent(every.iter().copied().filter(|call| named(call)));
        let own = Usage::spent(every.iter().copied().filter(|call| led(call)));
        let agent: Vec<Count> = billed
            .iter()
            .filter(|turn| {
                turn.first().is_some_and(|first| {
                    let spawned =
                        first.call.placed(|_place, _opening, trigger, _elapsed| trigger == Some(Trigger::Spawned));
                    !led(first.call) && !spawned
                })
            })
            .filter_map(|turn| {
                let context = |each: &Billed<'_>| Usage { output: Count::default(), ..Usage::of(each.call) };
                turn.iter().map(|each| context(each).whole(|held| held)).max()
            })
            .collect();
        let per_turn = Count::shared(Count::total(agent.iter().copied()), Count::of(&agent));
        let turned: BTreeMap<PullId, Count> =
            Count::grouped(turns.iter().flat_map(|turn| {
                turn.values.iter().filter_map(|share| share.value.pull()).collect::<BTreeSet<PullId>>()
            }));
        let pulls = turned
            .into_iter()
            .map(|(pull, taken)| {
                let ci_runs = ran.get(&pull).copied().unwrap_or_default();
                PullCost {
                    pull,
                    turns: Bound::of(taken, bars.turns_per_pull),
                    ci_runs: Bound::of(ci_runs, bars.ci_runs_per_pull),
                }
            })
            .collect();
        Targets {
            pulls,
            opus: Bound::share(opus, whole, bars.opus),
            primary: Bound::share(own, whole, bars.primary),
            context_per_agent_turn: per_turn,
        }
    }
}

impl Usage {
    fn of(call: &CallSpent) -> Usage {
        call.spending(|fresh, written, read, output| Usage {
            fresh: fresh.counted(|count| count),
            written: written.counted(|count| count),
            read: read.counted(|count| count),
            output: output.counted(|count| count),
        })
    }

    fn spent<'call>(chosen: impl Iterator<Item = &'call CallSpent>) -> Usage {
        Usage::total(chosen.map(Usage::of))
    }

    fn whole<Held>(self, built: impl FnOnce(Count) -> Held) -> Held {
        built(Count::total([self.fresh, self.written, self.read, self.output]))
    }
}

impl Totals {
    fn of(calls: &[CallSpent], turns: &[Turn], billed: &[&Billed<'_>], specs: &[Spec]) -> Totals {
        let models = Totals::grouped(calls, Totals::named).into_iter().map(|(model, each)| ModelTotal {
            model: model.clone(),
            calls: Count::of(&each),
            usage: Usage::spent(each.into_iter()),
        });
        let triggers = Totals::grouped(turns, |turn| turn.trigger).into_iter().map(|(trigger, each)| TriggerTotal {
            trigger,
            turns: Count::of(&each),
            usage: Usage::total(each.into_iter().map(|turn| turn.usage)),
        });
        let shares: Vec<&ActivityTotal> = turns.iter().flat_map(|turn| turn.activities.iter()).collect();
        let activities: Vec<ActivityTotal> = Totals::grouped(&shares, |share| share.activity.clone())
            .into_iter()
            .map(|(activity, each)| ActivityTotal {
                activity,
                calls: Count::total(each.iter().map(|share| share.calls)),
                usage: Usage::total(each.iter().map(|share| share.usage)),
            })
            .collect();
        let parts: Vec<&ValueShare> = turns.iter().flat_map(|turn| turn.values.iter()).collect();
        let values: Vec<ValueTotal> = Totals::grouped(&parts, |share| share.value.clone())
            .into_iter()
            .map(|(value, each)| ValueTotal {
                value,
                turns: Count::of(&each),
                calls: Count::total(each.iter().map(|share| share.calls)),
                usage: Usage::total(each.iter().map(|share| share.usage)),
                wall: Millis::total(each.iter().map(|share| share.wall)),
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
                pulls: cited.iter().map(|part| part.feature.made(|pull| pull)).collect(),
                turns: Count::total(cited.iter().map(|part| part.total.turns)),
                calls: Count::total(cited.iter().map(|part| part.total.calls)),
                usage: Usage::total(cited.iter().map(|part| part.total.usage)),
            })
            .collect();
        let unclassified = Unclassified {
            calls_by_activity: Count::total(
                activities
                    .iter()
                    .filter(|total| matches!(total.activity, Activity::Unclassified(_)))
                    .map(|total| total.calls),
            ),
            turns_by_trigger: Count::of(
                turns.iter().filter(|turn| matches!(turn.trigger, Some(Trigger::Unclassified) | None)),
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

    fn named(call: &CallSpent) -> &ModelName {
        call.made(|_message, _session, _at, model| model)
    }

    fn grouped<'rows, Row, Key: Ord>(
        rows: &'rows [Row],
        key: impl Fn(&'rows Row) -> Key,
    ) -> BTreeMap<Key, Vec<&'rows Row>> {
        BTreeMap::total(rows.iter().map(|row| BTreeMap::from([(key(row), vec![row])])))
    }
}
