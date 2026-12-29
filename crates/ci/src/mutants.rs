use std::collections::{BTreeMap, BTreeSet};
use std::convert::Infallible;
use std::fmt;
use std::process::ExitCode;

use console_ports::{Answer, Argument};
use file_ports::Location;
use github_ports::{Annotation, Level, Message, OutputName, OutputValue, StepOutput};
use grammar::Grammar;
use grammar::lines::Lines;
use json_derive::{Foreign, Ours};
use json_ports::{Json, JsonFailure};
use machine::{Asking, Ended, FileOf, Request, State, Step};
use machine_derive::Asking;
use newtype::{Guarded, Newtype, Wrapping};
use newtype_derive::{Deserialize, Newtype, Serialize};
use pipeline::{Measure, Stepping, Walk};

use crate::cone::{Before, Crate, Metadata, Numstat, Reached};
use crate::failure::Failure;
use crate::kills::Mutant;
use crate::named::{Count, Word};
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

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize)]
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
    mutants: Tally,
    crates: BTreeMap<Crate, Tally>,
    kinds: BTreeMap<Genre, Tally>,
}

pipeline::measured! {
    #[derive(Debug)]
    struct Partition {
        selected: Mutants,
        unselected: Mutants,
    }
}

#[derive(Newtype, Serialize, Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Scope(Vec<Word>);

#[derive(Ours, Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct Shard {
    scopes: Vec<Scope>,
}

#[derive(Foreign, Debug, serde::Deserialize)]
pub(crate) struct Shards(Vec<Shard>);

#[derive(Clone, Debug)]
struct Filling {
    scopes: Vec<Scope>,
    tally: Tally,
}

#[derive(Debug)]
struct Packing {
    filled: Vec<Filling>,
}

#[derive(Debug)]
struct Piece {
    scope: Scope,
    tally: Tally,
}

#[derive(Newtype, Clone, Copy, Debug)]
struct Capacity(usize);

#[derive(Newtype, Clone, Copy, Debug)]
struct Slices(usize);

#[derive(Newtype, Clone, Copy, Debug)]
struct Slice(usize);

#[derive(Debug)]
struct Sharing {
    mutated: Crate,
    tally: Tally,
    slices: Slices,
}

#[derive(Newtype, Serialize, Clone, Debug)]
struct Tested(String);

#[derive(Ours, Debug, serde::Serialize)]
struct Picked {
    tested: Vec<Tested>,
    depended: Vec<Crate>,
}

pipeline::measured! {
    #[derive(Newtype, Serialize, Clone, Copy, Debug)]
    pub(crate) struct Tally(usize);
}

#[derive(Newtype, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Root(Location);

#[derive(Debug)]
struct Changed<'cone> {
    tested: BTreeSet<Root>,
    depended: BTreeMap<Crate, Root>,
    cone: &'cone Reached,
}

#[derive(Debug)]
struct Selecting<'plan> {
    in_diff: &'plan BTreeSet<Mutant>,
    changed: &'plan Changed<'plan>,
}

#[derive(Debug)]
struct Planned<'plan> {
    changed: &'plan Changed<'plan>,
    selected: Tally,
    count: Tally,
    in_diff: &'plan BTreeSet<Mutant>,
    shards: &'plan Shards,
    census: &'plan Census,
}

impl State for Plan {
    type Next = Step<Writing, Result<Answer, Failure>>;

    fn next(self, read: <Self::Asks as Request>::Answer) -> Step<Writing, Result<Answer, Failure>> {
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

    fn judged(self, read: <<Plan as Asking>::Asks as Request>::Answer) -> Result<Writing, Failure> {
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
        let planning = Count::new(selected.0.len().div_ceil(Plan::PER_SHARD));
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
        let answer = Answer::new(ExitCode::SUCCESS).showing(scope).showing(plan).showing(counted);
        Ok(Writing::answering(answer)
            .writing(self.unselected.write(&names)?)
            .writing(self.shards.write(&shards)?)
            .appending(self.output.append(&shards.output()?)?))
    }
}

impl Mutants {
    pub(crate) fn tally(&self) -> Tally {
        Tally(self.0.len())
    }

    fn crates(&self) -> BTreeMap<Crate, Tally> {
        Measure::total(self.0.iter().map(|mutant| BTreeMap::from([(mutant.package.clone(), Tally(1))])))
    }
}

impl Grammar for Mutants {
    type Unread = JsonFailure;

    fn parsed(text: &str) -> Result<Mutants, JsonFailure> {
        Json::first(text).unwrap_or_else(|| Ok(Vec::new())).map(Mutants)
    }
}

impl Grammar for Unselected {
    type Unread = Infallible;

    fn parsed(text: &str) -> Result<Unselected, Infallible> {
        Ok(Unselected(Lines::from(text).into_iter().map(Mutant::new).collect()))
    }
}

impl fmt::Display for Unselected {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0.iter().flat_map(|mutant| [mutant.inner(), "\n"]).collect::<String>())
    }
}

impl Grammar for Shards {
    type Unread = Failure;

    fn parsed(text: &str) -> Result<Shards, Failure> {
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
        let kinds = listed.0.iter().map(|mutant| BTreeMap::from([(mutant.genre, Tally::new(1))]));
        Census { mutants: listed.tally(), crates: listed.crates(), kinds: Measure::total(kinds) }
    }

    pub(crate) fn said(&self) -> Result<Message, Failure> {
        Json::Compact.written(self).map(Message::new).map_err(Failure::Unserialized)
    }
}

impl Selecting<'_> {
    fn parted(&self, mutant: Listed) -> Partition {
        let reached = self.changed.tested.iter().any(|root| mutant.file.under(&root.0).is_some());
        let depended = self.changed.depended.values().any(|root| mutant.file.under(&root.0).is_some());
        let blind = matches!(self.changed.cone, Reached::Every { .. });
        if blind || self.in_diff.contains(&mutant.name) || reached || depended {
            Partition { selected: Mutants(vec![mutant]), ..Partition::default() }
        } else {
            Partition { unselected: Mutants(vec![mutant]), ..Partition::default() }
        }
    }
}

impl<'cone> Changed<'cone> {
    fn of(numstat: &Numstat, metadata: &Metadata, cone: &'cone Reached) -> Changed<'cone> {
        let inside = metadata.inside();
        let depended: BTreeMap<Crate, Root> = match cone {
            Reached::Every { .. } => BTreeMap::new(),
            Reached::Crates { depended, .. } => {
                depended.keys().filter_map(|name| Some((name.clone(), Root(inside.get(name)?.clone())))).collect()
            }
        };
        Changed { tested: numstat.tested().into_iter().map(Root).collect(), depended, cone }
    }
}

impl Changed<'_> {
    const UNREAD: &'static str = "mutants: the base metadata is unread, so every one reruns";

    fn said(&self) -> Result<Message, Failure> {
        match self.cone {
            Reached::Every { unread, .. } => Ok(Message::new(format!("{}: {unread}", Changed::UNREAD))),
            Reached::Crates { .. } => {
                let tested = self.tested.iter().map(|root| Tested(root.0.display().to_string())).collect();
                let picked = Picked { tested, depended: self.depended.keys().cloned().collect() };
                Json::Compact.written(&picked).map(Message::new).map_err(Failure::Unserialized)
            }
        }
    }
}

impl Shards {
    const OUTPUT: &'static str = "shards";

    pub(crate) fn planned(selected: &Mutants, count: Count) -> Shards {
        let capacity = Capacity::new(selected.0.len().div_ceil(*count.inner().max(&1)).max(1));
        let sharing = selected.crates().into_iter().map(|(mutated, tally)| Sharing::of(mutated, tally, capacity));
        Shards::packed(sharing.flat_map(|scope| scope.pieces()).collect(), count)
    }

    fn packed(pieces: Vec<Piece>, count: Count) -> Shards {
        let mut largest = pieces;
        largest.sort_by(|one, two| two.tally.inner().cmp(one.tally.inner()).then(one.scope.cmp(&two.scope)));
        let empty = Packing { filled: vec![Filling::default(); *count.inner()] };
        let Packing { filled } = Walk::stepped(empty, largest);
        Shards(filled.into_iter().filter_map(Filling::held).collect())
    }

    pub(crate) fn tally(&self) -> Tally {
        Tally(self.0.len())
    }

    pub(crate) fn scopes(&self, shard: Count) -> Option<&[Scope]> {
        self.0.get(*shard.inner()).map(|held| held.scopes.as_slice())
    }

    pub(crate) fn output(&self) -> Result<StepOutput, Failure> {
        let indices: Vec<Count> = (0..self.0.len()).map(Count::new).collect();
        let listed = Json::Compact.written(&indices).map_err(Failure::Unserialized)?;
        let value = OutputValue::try_new(listed).map_err(Failure::Unassigned)?;
        let name = OutputName::try_new(String::from(Shards::OUTPUT)).map_err(Failure::Unassigned)?;
        Ok(StepOutput::new(name, value))
    }
}

impl Default for Filling {
    fn default() -> Filling {
        Filling { scopes: Vec::new(), tally: Tally(0) }
    }
}

impl Stepping for Packing {
    type Item = Piece;

    fn stepped(self, piece: Piece) -> Packing {
        let Packing { filled } = self;
        let least = filled.iter().enumerate().min_by_key(|(_at, held)| *held.tally.inner());
        let emptiest = least.map(|(at, _held)| at);
        let placed = filled
            .into_iter()
            .enumerate()
            .map(|(at, held)| if Some(at) == emptiest { held.joined(&piece) } else { held });
        Packing { filled: placed.collect() }
    }
}

impl Filling {
    fn joined(self, piece: &Piece) -> Filling {
        let Filling { scopes, tally } = self;
        let held = scopes.into_iter().chain([piece.scope.clone()]).collect();
        Filling { scopes: held, tally: Tally(tally.inner() + piece.tally.inner()) }
    }

    fn held(self) -> Option<Shard> {
        let Filling { scopes, .. } = self;
        (!scopes.is_empty()).then_some(Shard { scopes })
    }
}

impl Sharing {
    const FIXED: [&'static str; 3] = ["--no-shuffle", "--sharding", "round-robin"];
    const SHARD: &'static str = "--shard";
    const PACKAGE: &'static str = "--package";
    const TESTED: &'static str = "--test-package";

    fn of(mutated: Crate, tally: Tally, capacity: Capacity) -> Sharing {
        let slices = Slices::new(tally.inner().div_ceil(*capacity.inner()).max(1));
        Sharing { mutated, tally, slices }
    }

    fn pieces(&self) -> Vec<Piece> {
        (0..*self.slices.inner()).map(Slice::new).map(|slice| self.piece(slice)).collect()
    }

    fn piece(&self, slice: Slice) -> Piece {
        let Sharing { mutated, tally, slices } = self;
        let sharded = [String::from(Sharing::SHARD), format!("{}/{}", slice.inner(), slices.inner())];
        let scoped =
            [Sharing::PACKAGE, Sharing::TESTED].into_iter().flat_map(|flag| [String::from(flag), mutated.to_string()]);
        let said = Sharing::FIXED.iter().map(|word| (*word).to_owned()).chain(sharded).chain(scoped);
        let scope = Scope::new(said.map(Word::new).collect());
        Piece { scope, tally: Tally(tally.inner().div_ceil(*slices.inner())) }
    }
}

impl Planned<'_> {
    fn annotations(&self) -> Result<[Annotation; 3], Failure> {
        let Planned { changed, selected, count, in_diff, shards, census } = self;
        let planned = format!(
            "mutants: {} of {} selected, {} in the diff, the rest carried forward as killed; in {} shards",
            selected.0,
            count.0,
            in_diff.len(),
            shards.tally().0
        );
        let said = [changed.said()?, Message::new(planned), census.said()?];
        Ok(said.map(|message| Annotation::new(Level::Notice, message)))
    }
}
