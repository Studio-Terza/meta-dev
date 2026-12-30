use std::collections::{BTreeMap, BTreeSet};
use std::convert::Infallible;
use std::fmt;
use std::str::FromStr;

use console_ports::{Answer, Argument, Code};
use dispatch_ports::{Call, Output};
use file_ports::Location;
use github_ports::{Annotation, Level, Message, OutputValue, StepOutput};
use grammar::Spelt;
use json_derive::{Foreign, Ours};
use json_ports::{Format, Json, JsonFailure};
use machine::{Ended, FileOf, Request, State, Step};
use machine_derive::Asking;
use newtype::{Count, Newtype};
use pipeline::{Measure, Stepping, Walk};
use timer_ports::Timeout;

use crate::cone::{Before, Changed, Crate, Metadata, Numstat, Touch};
use crate::failure::Failure;
use crate::kills::Mutant;
use crate::shard::Bearing;
use crate::writing::Writing;

#[derive(Asking, Debug)]
pub(crate) struct Plan {
    #[asks]
    workspace: FileOf<Mutants>,
    #[asks]
    diff: FileOf<Mutants>,
    #[asks]
    changed: FileOf<Numstat>,
    #[asks]
    base: FileOf<Before>,
    #[asks]
    head: FileOf<Metadata>,
    unselected: FileOf<Unselected>,
    shards: FileOf<Shards>,
    output: FileOf<StepOutput>,
}

pipeline::measured! {
    #[derive(Foreign, Debug)]
    pub(crate) struct Mutants(Vec<Listed>);
}

#[derive(Foreign, Clone, Debug, Default)]
pub(crate) struct Unselected(Vec<Mutant>);

#[derive(Foreign, Clone, Debug, PartialEq, Eq, serde::Deserialize)]
pub(crate) struct Listed {
    name: Mutant,
    file: Location,
    package: Crate,
    genre: Genre,
}

#[derive(Ours, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Deserialize, serde::Serialize)]
pub(crate) enum Genre {
    FnValue,
    BinaryOperator,
    UnaryOperator,
    StructField,
    MatchArm,
    MatchArmGuard,
}

#[derive(Ours, Debug, serde::Serialize)]
pub(crate) struct Census {
    mutants: Count,
    crates: BTreeMap<Crate, Count>,
    kinds: BTreeMap<Genre, Count>,
}

pipeline::measured! {
    #[derive(Debug)]
    struct Partition {
        selected: Mutants,
        unselected: Mutants,
    }
}

#[derive(Ours, serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Scope {
    package: Crate,
    slice: Count,
    slices: Count,
}

#[derive(Ours, Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct Shard {
    scopes: Vec<Scope>,
}

#[derive(Foreign, Debug, serde::Deserialize)]
pub(crate) struct Shards(Vec<Shard>);

pipeline::measured! {
    #[derive(Clone, Debug)]
    struct Filling {
        scopes: Vec<Scope>,
        tally: Count,
    }
}

#[derive(Debug)]
struct Packing {
    filled: Vec<Filling>,
}

#[derive(Debug)]
struct Selecting<'plan> {
    in_diff: &'plan BTreeSet<Mutant>,
    changed: &'plan Changed<'plan>,
}

#[derive(Debug)]
struct Planned<'plan> {
    changed: &'plan Changed<'plan>,
    selected: Count,
    count: Count,
    in_diff: &'plan BTreeSet<Mutant>,
    shards: &'plan Shards,
    census: &'plan Census,
}

impl State for Plan {
    type Next = Step<Writing, Result<Answer, Failure>>;

    fn next(self, read: Self::Answer) -> Step<Writing, Result<Answer, Failure>> {
        match self.judged(read) {
            Ok(writing) => Step::Next(writing),
            Err(failure) => Step::Ended(Ended::new(Err(failure))),
        }
    }
}

impl TryFrom<&[Argument]> for Plan {
    type Error = Failure;

    fn try_from(given: &[Argument]) -> Result<Plan, Failure> {
        let [workspace, diff, changed, base, head, unselected, shards, output] = given else {
            return Err(Failure::Usage);
        };
        Ok(Plan {
            workspace: workspace.into(),
            diff: diff.into(),
            changed: changed.into(),
            base: base.into(),
            head: head.into(),
            unselected: unselected.into(),
            shards: shards.into(),
            output: output.into(),
        })
    }
}

impl Plan {
    const PER_SHARD: usize = 120;

    fn judged(self, read: <Plan as Request>::Answer) -> Result<Writing, Failure> {
        let PlanAsks { workspace: listed, diff, changed: rows, base, head } = read;
        let (workspace, Mutants(within)) = (listed?, diff?);
        let (before, metadata, numstat) = (base?, head?, rows?);
        let census = Census::of(&workspace);
        let in_diff: BTreeSet<Mutant> = within.into_iter().map(|mutant| mutant.name).collect();
        let cone = metadata.reached(before, &numstat);
        let changed = Changed::of(&numstat, &metadata, &cone);
        let count = workspace.tally();
        let selecting = Selecting { in_diff: &in_diff, changed: &changed };
        let Partition { selected, unselected } =
            Partition::total(workspace.0.into_iter().map(|mutant| selecting.parted(mutant)));
        let planning = Count::of(selected.0.chunks(Plan::PER_SHARD));
        let shards = Shards::planned(&selected, planning);
        let names = Unselected(unselected.0.into_iter().map(|mutant| mutant.name).collect());
        let telling = Planned {
            changed: &changed,
            selected: selected.tally(),
            count,
            in_diff: &in_diff,
            shards: &shards,
            census: &census,
        };
        let [scope, plan, counted] = telling.annotations()?;
        let answer = Answer::new(Code::Passed).showing(scope).showing(plan).showing(counted);
        Ok(Writing::answering(answer)
            .writing(self.unselected.write(&names)?)
            .writing(self.shards.write(&shards)?)
            .appending(self.output.append(&shards.output()?)?))
    }
}

impl Mutants {
    pub(crate) fn tally(&self) -> Count {
        Count::of(&self.0)
    }

    fn crates(&self) -> BTreeMap<Crate, Count> {
        Measure::total(self.0.iter().map(|mutant| BTreeMap::from([(mutant.package.clone(), Count::ONE)])))
    }
}

impl FromStr for Mutants {
    type Err = JsonFailure;

    fn from_str(text: &str) -> Result<Mutants, JsonFailure> {
        Json::first(text).unwrap_or_else(|| Ok(Vec::new())).map(Mutants)
    }
}

impl FromStr for Unselected {
    type Err = Infallible;

    fn from_str(text: &str) -> Result<Unselected, Infallible> {
        Mutant::lined(text).map(Unselected)
    }
}

impl fmt::Display for Unselected {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0.iter().map(|mutant| format!("{mutant}\n")).collect::<Vec<String>>().concat())
    }
}

impl FromStr for Shards {
    type Err = Failure;

    fn from_str(text: &str) -> Result<Shards, Failure> {
        Json::read(text).map_err(Failure::Shards)
    }
}

impl fmt::Display for Shards {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(formatter, "{}", Json::Compact.written(&self.0).map_err(|_unwritten| fmt::Error)?)
    }
}

impl Census {
    pub(crate) fn of(listed: &Mutants) -> Census {
        let kinds = listed.0.iter().map(|mutant| BTreeMap::from([(mutant.genre, Count::ONE)]));
        Census { mutants: listed.tally(), crates: listed.crates(), kinds: Measure::total(kinds) }
    }

    pub(crate) fn said(&self) -> Result<Message, Failure> {
        Ok(Message::said(&Json::Compact.written(self).map_err(Failure::Unserialized)?))
    }
}

impl Selecting<'_> {
    fn parted(&self, mutant: Listed) -> Partition {
        if self.in_diff.contains(&mutant.name) || self.changed.touch(&mutant.file) == Touch::Touched {
            Partition { selected: Mutants(vec![mutant]), ..Partition::default() }
        } else {
            Partition { unselected: Mutants(vec![mutant]), ..Partition::default() }
        }
    }
}

impl Shards {
    const OUTPUT: &'static str = "shards";

    pub(crate) fn planned(selected: &Mutants, count: Count) -> Shards {
        let capacity = selected.tally().over(count);
        let sliced =
            selected.crates().into_iter().flat_map(|(package, tally)| Filling::sliced(&package, tally, capacity));
        let mut largest: Vec<Filling> = sliced.collect();
        largest.sort_by(|one, two| two.tally.cmp(&one.tally).then(one.scopes.cmp(&two.scopes)));
        let empty = Packing { filled: count.below().map(|_shard| Filling::default()).collect() };
        let Packing { filled } = Walk::stepped(empty, largest);
        Shards(filled.into_iter().filter_map(Filling::held).collect())
    }

    pub(crate) fn tally(&self) -> Count {
        Count::of(&self.0)
    }

    pub(crate) fn scopes(&self, shard: Count) -> Option<&[Scope]> {
        let held = self.tally().below().zip(&self.0).find(|(at, _held)| *at == shard);
        held.map(|(_at, filled)| filled.scopes.as_slice())
    }

    pub(crate) fn output(&self) -> Result<StepOutput, Failure> {
        let indices: Vec<Count> = self.tally().below().collect();
        let listed = Json::Compact.written(&indices).map_err(Failure::Unserialized)?;
        let value = OutputValue::showing(&listed).map_err(Failure::Unassigned)?;
        let name = Shards::OUTPUT.parse().map_err(Failure::Unassigned)?;
        Ok(StepOutput::new(name, value))
    }
}

impl Scope {
    const PROGRAM: &'static str = "cargo";
    const FIXED: [&'static str; 6] = ["mutants", "--colors", "never", "--no-shuffle", "--sharding", "round-robin"];
    const SHARD: &'static str = "--shard";
    const OUTPUT: &'static str = "--output";
    const PACKAGE: &'static str = "--package";
    const TESTED: &'static str = "--test-package";
    const CURRENT: &'static str = ".";

    const GATING: [&'static str; 1] = ["--iterate"];
    const SWEEPING: [&'static str; 2] = ["--", "--no-fail-fast"];

    pub(crate) fn spawn(&self, output: &Location, bearing: Bearing) -> Call {
        let passed: &[&str] = match bearing {
            Bearing::Gate => &Scope::GATING,
            Bearing::Sweep => &Scope::SWEEPING,
        };
        let Scope { package, slice, slices } = self;
        let sharded = [String::from(Scope::SHARD), format!("{slice}/{slices}")];
        let named = [String::from(Scope::OUTPUT), output.display().to_string()];
        let scoped = [Scope::PACKAGE, Scope::TESTED].map(|flag| [String::from(flag), package.to_string()]);
        let owned = |words: &[&str]| words.iter().map(|word| (*word).to_owned()).collect::<Vec<String>>();
        let arguments =
            owned(&Scope::FIXED).into_iter().chain(sharded).chain(named).chain(scoped.into_iter().flatten());
        let spoken = arguments.chain(owned(passed)).collect();
        let here = Location::from(Scope::CURRENT);
        Call::new(Scope::PROGRAM, spoken, here, Timeout::LONGEST).printing(Output::Inherited)
    }
}

impl Stepping for Packing {
    type Item = Filling;

    fn stepped(self, piece: Filling) -> Packing {
        let Packing { filled } = self;
        let least = filled.iter().enumerate().min_by_key(|(_at, held)| held.tally);
        let emptiest = least.map(|(at, _held)| at);
        let shares = filled.into_iter().enumerate();
        let placed = shares.map(|(at, held)| if Some(at) == emptiest { held.joined(piece.clone()) } else { held });
        Packing { filled: placed.collect() }
    }
}

impl Filling {
    fn sliced(package: &Crate, tally: Count, capacity: Count) -> Vec<Filling> {
        let slices = tally.over(capacity);
        let scopes = slices.below().map(|slice| Scope { package: package.clone(), slice, slices });
        scopes.map(|scope| Filling { scopes: vec![scope], tally: tally.over(slices) }).collect()
    }

    fn held(self) -> Option<Shard> {
        let Filling { scopes, .. } = self;
        (!scopes.is_empty()).then_some(Shard { scopes })
    }
}

impl Planned<'_> {
    fn annotations(&self) -> Result<[Annotation; 3], Failure> {
        let Planned { changed, selected, count, in_diff, shards, census } = self;
        let planned = format!(
            "mutants: {} of {} selected, {} in the diff, the rest carried forward as killed; in {} shards",
            selected,
            count,
            in_diff.len(),
            shards.tally()
        );
        let said = [changed.said()?, Message::new(planned), census.said()?];
        Ok(said.map(|message| Annotation::new(Level::Notice, message)))
    }
}
