use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::process::ExitCode;

use derive::Ours;

use console_ports::{Answer, Shown};
use file_ports::{Location, Naming, Part, Text};
use github_ports::{Annotation, Level, Message, OutputName, OutputValue, StepOutput};
use grammar::Grammar;
use grammar::lines::{Fields, Lines};
use grammar::mutant::MutantName;
use json_ports::Json;
use machine::{Answerer, Append, Driven, Ended, Played, Read, Refusal, State, Step, Tape, Write, Written};
use newtype::{Newtype, Serialize, Wrapping};
use pipeline::Measure;

use crate::cone::{Crate, Metadata, Reached};
use crate::failure::Failure;
use crate::kills::{Binary, BinaryName, Mutant, Package, Reach};
use crate::named::{File, Row};

#[derive(Debug)]
struct Selection {
    names: Text,
    output: Text,
    answer: Answer,
}

#[derive(Clone, Debug)]
pub struct Plan {
    workspace: File,
    diff: File,
    changed: File,
    reach: File,
    base: File,
    head: File,
    unselected: File,
    output: File,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize)]
pub(crate) struct Listed {
    name: Mutant,
    file: File,
    package: Crate,
}

pipeline::measured! {
    #[derive(Debug)]
    struct Partition {
        selected: Vec<Listed>,
        unselected: Vec<Listed>,
    }
}

#[derive(Newtype, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Watched(BTreeSet<Crate>);

#[derive(Newtype, Serialize, Clone, Debug)]
struct Name(String);

#[derive(Newtype, Serialize, Clone, Debug)]
struct Args(String);

#[derive(Ours, Clone, Debug, serde::Serialize)]
struct Shard {
    name: Name,
    args: Args,
}

#[derive(Debug)]
pub(crate) struct Shards(Vec<Shard>);

#[derive(Newtype, Clone, Copy, Debug)]
struct Pieces(usize);

#[derive(Newtype, Clone, Copy, Debug)]
struct Piece(usize);

#[derive(Debug)]
struct Sharing {
    lead: Crate,
    mutated: BTreeSet<Crate>,
    tested: BTreeSet<Crate>,
    pieces: Pieces,
}

pipeline::measured! {
    #[derive(Debug)]
    struct Holding {
        mutated: BTreeSet<Crate>,
        tally: Tally,
    }
}

#[derive(Newtype, Serialize, Clone, Debug)]
struct Tested(String);

#[derive(Ours, Debug, serde::Serialize)]
struct Picked {
    tested: Vec<Tested>,
    reaching: Vec<Binary>,
    depended: Vec<Crate>,
}

pipeline::measured! {
    #[derive(Newtype, Clone, Copy, Debug)]
    pub(crate) struct Tally(usize);
}

#[derive(Newtype, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Root(Location);

#[derive(Newtype, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Key(String);

#[derive(Debug)]
struct Changed<'cone> {
    tested: BTreeSet<Root>,
    binaries: BTreeSet<Binary>,
    depended: BTreeMap<Crate, Root>,
    cone: &'cone Reached,
}

#[derive(Debug, Default)]
struct Killers(BTreeMap<Key, BTreeSet<Binary>>);

#[derive(Debug)]
struct Selecting<'plan> {
    in_diff: &'plan BTreeSet<Mutant>,
    changed: &'plan Changed<'plan>,
    killers: &'plan Killers,
}

#[derive(Debug)]
struct Planned<'plan> {
    changed: &'plan Changed<'plan>,
    selected: &'plan [Listed],
    count: Tally,
    in_diff: &'plan BTreeSet<Mutant>,
    shards: &'plan Shards,
}

#[derive(State, Debug)]
#[state(Next = Step<Writing, Result<Answer, Failure>>, by = Plan::reading)]
struct Reading {
    #[asks]
    reads: Vec<Read>,
    plan: Plan,
}

#[derive(State, Debug)]
#[state(Next = Step<Appending, Result<Answer, Failure>>, by = Plan::writing)]
struct Writing {
    #[asks]
    write: Write,
    append: Append,
    plan: Plan,
    answer: Answer,
}

#[derive(State, Debug)]
#[state(Next = Ended<Result<Answer, Failure>>, by = Plan::appending)]
struct Appending {
    #[asks]
    append: Append,
    plan: Plan,
    answer: Answer,
}

impl Plan {
    const PER_SHARD: usize = 120;

    pub(crate) fn new([workspace, diff, changed, reach, base, head, unselected, output]: [File; 8]) -> Plan {
        Plan { workspace, diff, changed, reach, base, head, unselected, output }
    }

    pub(crate) fn played<A: Answerer>(self, tape: Tape<A>) -> Played<Result<Answer, Failure>> {
        Reading { reads: File::reads(&self.inputs()), plan: self }.driven(tape)
    }

    fn inputs(&self) -> [File; 6] {
        [
            self.workspace.clone(),
            self.diff.clone(),
            self.changed.clone(),
            self.reach.clone(),
            self.base.clone(),
            self.head.clone(),
        ]
    }

    fn selection([listed, diff, numstat, reached, base, head]: [Text; 6]) -> Result<Selection, Failure> {
        let workspace = Listed::all(&listed)?;
        let in_diff: BTreeSet<Mutant> = Listed::all(&diff)?.into_iter().map(|mutant| mutant.name).collect();
        let killers = Killers::from(&Json::first::<Reach>(reached.read()).unwrap_or_else(|| Ok(Reach::default()))?);
        let metadata = Metadata::read(&head)?;
        let cone = metadata.reached(&base, &numstat)?;
        let changed = Changed::read(&numstat, &killers, &metadata, &cone)?;
        let count = Tally(workspace.len());
        let selecting = Selecting { in_diff: &in_diff, changed: &changed, killers: &killers };
        let Partition { selected, unselected } =
            Partition::total(workspace.into_iter().map(|mutant| selecting.parted(mutant)));
        let shards = Shards::planned(&selected, &metadata.seers());
        let names = Text::new(unselected.iter().flat_map(|mutant| [mutant.name.inner().as_str(), "\n"]).collect());
        let output = Text::new(Shown::said(shards.output()?).read().to_owned());
        let planned = Planned { changed: &changed, selected: &selected, count, in_diff: &in_diff, shards: &shards };
        let [scope, plan] = planned.annotations()?;
        let answer = Answer::new(ExitCode::SUCCESS).showing(scope).showing(plan);
        Ok(Selection { names, output, answer })
    }

    fn reading(state: Reading, read: Vec<Result<Text, Refusal>>) -> Step<Writing, Result<Answer, Failure>> {
        let Reading { plan, .. } = state;
        match File::texts(plan.inputs(), read).and_then(Plan::selection) {
            Ok(Selection { names, output, answer }) => {
                let write = Write(plan.unselected.asked(), names);
                let append = Append(plan.output.asked(), output);
                Step::Next(Writing { write, append, plan, answer })
            }
            Err(failure) => Step::Ended(Ended(Err(failure))),
        }
    }

    fn writing(state: Writing, written: Result<Written, Refusal>) -> Step<Appending, Result<Answer, Failure>> {
        let Writing { append, plan, answer, .. } = state;
        match written {
            Ok(Written) => Step::Next(Appending { append, plan, answer }),
            Err(said) => Step::Ended(Ended(Err(Failure::Unwritable { path: plan.unselected, said }))),
        }
    }

    fn appending(state: Appending, appended: Result<Written, Refusal>) -> Ended<Result<Answer, Failure>> {
        let Appending { plan, answer, .. } = state;
        Ended(appended.map(|Written| answer).map_err(|said| Failure::Unwritable { path: plan.output, said }))
    }
}

impl Listed {
    pub(crate) fn all(text: &Text) -> Result<Vec<Listed>, Failure> {
        Ok(Json::first(text.read()).unwrap_or_else(|| Ok(Vec::new()))?)
    }
}

impl Selecting<'_> {
    fn parted(&self, mutant: Listed) -> Partition {
        let reached = match self.killers.of(&mutant.name) {
            Some(killers) => killers.iter().any(|binary| self.changed.binaries.contains(binary)),
            None => self.changed.tested.iter().any(|root| mutant.file.inner().under(&root.0).is_some()),
        };
        let depended = self.changed.depended.values().any(|root| mutant.file.inner().under(&root.0).is_some());
        let blind = matches!(self.changed.cone, Reached::Every { .. });
        if blind || self.in_diff.contains(&mutant.name) || reached || depended {
            Partition { selected: vec![mutant], unselected: Vec::new() }
        } else {
            Partition { selected: Vec::new(), unselected: vec![mutant] }
        }
    }
}

impl Killers {
    fn key(name: &Mutant) -> Key {
        let read = MutantName::read(name.inner());
        Key(read.map_or_else(|| name.inner().clone(), |placed| [placed.file, ":", placed.said].concat()))
    }

    fn of(&self, name: &Mutant) -> Option<&BTreeSet<Binary>> {
        self.0.get(&Killers::key(name))
    }

    fn packaged(&self, package: &Package) -> BTreeSet<Binary> {
        self.0.values().flatten().filter(|binary| binary.package() == package).cloned().collect()
    }
}

impl From<&Reach> for Killers {
    fn from(reach: &Reach) -> Killers {
        let edges = reach.rows().flat_map(|row| {
            let binary = row.test().binary();
            row.killed().iter().map(move |mutant| (Killers::key(mutant), binary.clone()))
        });
        Killers(Measure::total(edges.map(|(key, binary)| BTreeMap::from([(key, BTreeSet::from([binary]))]))))
    }
}

impl<'cone> Changed<'cone> {
    const TESTS: &'static str = "tests";
    const SOURCE: &'static str = "rs";

    fn read(
        numstat: &Text,
        killers: &Killers,
        metadata: &Metadata,
        cone: &'cone Reached,
    ) -> Result<Changed<'cone>, Failure> {
        let paths: Vec<Location> = Lines::from(numstat.read())
            .into_iter()
            .map(|line| match Fields::from(line.as_str()).as_ref() {
                [_, _, path] => Ok(Location::from(path.as_str())),
                _ => Err(Failure::Numstat(Row::new(line))),
            })
            .collect::<Result<_, Failure>>()?;
        let inside = metadata.inside();
        let depended: BTreeMap<Crate, Root> = match cone {
            Reached::Every { .. } => BTreeMap::new(),
            Reached::Crates { depended, .. } => {
                depended.keys().filter_map(|name| Some((name.clone(), Root(inside.get(name)?.clone())))).collect()
            }
        };
        let tests = Part::Named(OsStr::new(Changed::TESTS));
        let tested: Vec<(Root, Option<BinaryName>)> = paths
            .iter()
            .filter(|path| path.components().any(|part| part == tests))
            .map(|path| {
                let root: Location = path.components().take_while(|part| *part != tests).collect();
                let below = path.components().skip_while(|part| *part != tests).nth(1);
                let named = below.map(|part| Location::new(part.as_os_str()));
                let binary = named.map(|first| {
                    let source = first.name(Naming::Extension) == Some(OsStr::new(Changed::SOURCE));
                    let stem = if source { first.name(Naming::Stem).unwrap_or_default() } else { first.as_os_str() };
                    BinaryName::new(stem.to_string_lossy().into_owned())
                });
                (Root(root), binary)
            })
            .collect();
        let binaries = tested
            .iter()
            .flat_map(|(root, binary)| {
                let package =
                    Package::new(root.0.name(Naming::Whole).unwrap_or_default().to_string_lossy().into_owned());
                let all = killers.packaged(&package);
                let named = binary.as_ref().map(|name| Binary::new(package.clone(), name.clone()));
                match named.filter(|pair| all.contains(pair)) {
                    Some(pair) => BTreeSet::from([pair]),
                    None => all,
                }
            })
            .collect();
        Ok(Changed { tested: tested.into_iter().map(|(root, _binary)| root).collect(), binaries, depended, cone })
    }
}

impl Changed<'_> {
    const UNREAD: &'static str = "mutants: the base metadata is unread, so every one reruns";

    fn said(&self) -> Result<Message, Failure> {
        match self.cone {
            Reached::Every { unread, .. } => Ok(Message::new(format!("{}: {unread}", Changed::UNREAD))),
            Reached::Crates { .. } => {
                let tested = self.tested.iter().map(|root| Tested(root.0.display().to_string())).collect();
                let reaching = Picked {
                    tested,
                    reaching: self.binaries.iter().cloned().collect(),
                    depended: self.depended.keys().cloned().collect(),
                };
                Json::Compact.written(&reaching).map(Message::new).map_err(Failure::Unserialized)
            }
        }
    }
}

impl Shards {
    const OUTPUT: &'static str = "shards";

    pub(crate) fn planned(selected: &[Listed], seers: &BTreeMap<Crate, BTreeSet<Crate>>) -> Shards {
        let held: BTreeMap<Watched, Holding> = Measure::total(selected.iter().map(|mutant| {
            let watched = Watched::new(seers.get(&mutant.package).cloned().unwrap_or_default());
            let holding = Holding { mutated: BTreeSet::from([mutant.package.clone()]), tally: Tally::new(1) };
            BTreeMap::from([(watched, holding)])
        }));
        let sharing = held.into_iter().filter_map(|(watched, holding)| Sharing::of(watched, holding));
        Shards(sharing.flat_map(|cohort| cohort.shards()).collect())
    }

    pub(crate) fn tally(&self) -> Tally {
        Tally(self.0.len())
    }

    pub(crate) fn output(&self) -> Result<StepOutput, Failure> {
        let listed = Json::Compact.written(&self.0).map_err(Failure::Unserialized)?;
        let value = OutputValue::try_new(listed).map_err(Failure::Unassigned)?;
        let name = OutputName::try_new(String::from(Shards::OUTPUT)).map_err(Failure::Unassigned)?;
        Ok(StepOutput::new(name, value))
    }
}

impl Sharing {
    const FIXED: [&'static str; 3] = ["--no-shuffle", "--sharding", "round-robin"];
    const SHARD: &'static str = "--shard";
    const PACKAGE: &'static str = "--package";
    const TESTED: &'static str = "--test-package";

    fn of(watched: Watched, holding: Holding) -> Option<Sharing> {
        let Holding { mutated, tally } = holding;
        let lead = mutated.first()?.clone();
        let pieces = Pieces::new(tally.inner().div_ceil(Plan::PER_SHARD).max(1));
        let Watched(seen) = watched;
        let tested = if seen.is_empty() { mutated.clone() } else { seen };
        Some(Sharing { lead, mutated, tested, pieces })
    }

    fn shards(&self) -> Vec<Shard> {
        (0..*self.pieces.inner()).map(Piece::new).map(|piece| self.shard(piece)).collect()
    }

    fn shard(&self, piece: Piece) -> Shard {
        let Sharing { lead, mutated, tested, pieces } = self;
        let (index, of) = (piece.inner(), pieces.inner());
        let sharded = format!("{} {index}/{of}", Sharing::SHARD);
        let packages = mutated.iter().map(|name| format!("{} {name}", Sharing::PACKAGE));
        let testing = tested.iter().map(|name| format!("{} {name}", Sharing::TESTED));
        let words: Vec<String> = Sharing::FIXED
            .iter()
            .map(|word| (*word).to_owned())
            .chain([sharded])
            .chain(packages)
            .chain(testing)
            .collect();
        Shard { name: Name::new(format!("{lead} {index}/{of}")), args: Args::new(words.join(" ")) }
    }
}

impl Planned<'_> {
    fn annotations(&self) -> Result<[Annotation; 2], Failure> {
        let Planned { changed, selected, count, in_diff, shards } = self;
        let planned = format!(
            "mutants: {} of {} selected, {} in the diff, the rest carried forward as killed; in {} shards",
            selected.len(),
            count.0,
            in_diff.len(),
            shards.tally().0
        );
        Ok([changed.said()?, Message::new(planned)].map(|said| Annotation::new(Level::Notice, said)))
    }
}
