use std::collections::BTreeMap;

use console_ports::Shown;
use design_messages::{CallSpent, Millis, ToolSpent};
use newtype::{Newtype, Ours, Serialize, Wrapping};
use transcript_ports::{MessageId, ModelName, SessionId, Spend, Trigger, Uuid, WorkingDirectory};

use super::activity::Activity;
use super::value::{Places, Value};
use crate::cli::Count;
use crate::cli::request::Encoded;
use crate::cli::request::spec::Spec;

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
    activity: Activity,
    value: Value,
    models: Vec<ModelName>,
    calls: Count,
    usage: Usage,
    wall: Option<Millis>,
    place: Option<WorkingDirectory>,
}

#[derive(Ours, serde::Serialize, Clone, Debug)]
struct ValueTotal {
    value: Value,
    turns: Count,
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
    turns: Count,
    usage: Usage,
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
}

#[derive(Ours, serde::Serialize, Debug)]
#[serde(rename_all = "snake_case")]
enum Row {
    Turn(Turn),
    Totals(Totals),
}

#[derive(Debug)]
pub struct Ledger {
    rows: Vec<Row>,
}

impl Ledger {
    pub fn of(calls: &[CallSpent], tools: &[ToolSpent], places: &Places, specs: &[Spec]) -> Ledger {
        let used: BTreeMap<&MessageId, Vec<&ToolSpent>> = tools.iter().fold(BTreeMap::new(), |mut used, tool| {
            used.entry(tool.message()).or_default().push(tool);
            used
        });
        let turns: Vec<Turn> = calls
            .chunk_by(|earlier, later| earlier.session() == later.session() && earlier.opening() == later.opening())
            .filter_map(|turn| Turn::of(turn, &used))
            .map(|turn| Turn { value: places.valued(turn.place.as_ref(), turn.trigger, specs), ..turn })
            .collect();
        let totals = Totals::of(calls, &turns, specs);
        Ledger { rows: turns.into_iter().map(Row::Turn).chain([Row::Totals(totals)]).collect() }
    }

    pub fn shown(&self) -> Shown {
        Shown::said(format!("{}\n", Encoded::lines(&self.rows).read()))
    }
}

impl Turn {
    fn of(calls: &[CallSpent], used: &BTreeMap<&MessageId, Vec<&ToolSpent>>) -> Option<Turn> {
        let first = calls.first()?;
        let largest = calls.iter().max_by_key(|call| call.spent(Spend::Output))?;
        let tools = used.get(largest.message()).map_or(&[][..], Vec::as_slice);
        let mut models: Vec<ModelName> = calls.iter().map(|call| call.model().clone()).collect();
        models.sort();
        models.dedup();
        Some(Turn {
            session: first.session().clone(),
            opening: first.opening().cloned(),
            trigger: first.trigger(),
            activity: Activity::of(tools),
            value: Value::Overhead,
            models,
            calls: Count::new(calls.len()),
            usage: calls.iter().fold(Usage::default(), Usage::added),
            wall: calls.iter().filter_map(CallSpent::elapsed).max(),
            place: calls.iter().rev().find_map(CallSpent::place).cloned(),
        })
    }
}

impl Usage {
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
    fn of(calls: &[CallSpent], turns: &[Turn], specs: &[Spec]) -> Totals {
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
        let activities =
            Totals::grouped(turns, |turn| turn.activity).into_iter().map(|(activity, each)| ActivityTotal {
                activity,
                turns: Count::new(each.len()),
                usage: each.into_iter().map(|turn| turn.usage).fold(Usage::default(), Usage::joined),
            });
        let values: Vec<ValueTotal> = Totals::grouped(turns, |turn| turn.value.clone())
            .into_iter()
            .map(|(value, each)| ValueTotal {
                value,
                turns: Count::new(each.len()),
                usage: each.iter().map(|turn| turn.usage).fold(Usage::default(), Usage::joined),
                wall: Sum(each
                    .iter()
                    .filter_map(|turn| turn.wall)
                    .map(Millis::into_inner)
                    .fold(0, i64::saturating_add)),
            })
            .collect();
        let headline = values.iter().filter(|total| Places::closed(&total.value, specs).is_some()).cloned().collect();
        let summed = |kept: fn(&Turn) -> bool| {
            turns.iter().filter(|turn| kept(turn)).map(|turn| turn.usage).fold(Usage::default(), Usage::joined)
        };
        Totals {
            models: models.collect(),
            triggers: triggers.collect(),
            activities: activities.collect(),
            headline,
            values,
            waste: summed(|turn| turn.activity == Activity::Wait || turn.value == Value::Overhead),
            forced: summed(|turn| matches!(turn.trigger, Some(Trigger::HookBlock | Trigger::Tick))),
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
