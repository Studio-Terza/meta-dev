use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::fmt;
use std::process::ExitCode;

use console_ports::{Answer, Shown};
use file_ports::{Location, Naming, Part, Text};
use github_ports::{Annotation, Level, Message, OutputName, OutputValue, StepOutput};
use grammar::Grammar;
use grammar::lines::{Fields, Lines};
use grammar::mutant::MutantName;
use json_ports::Json;
use machine::{Append, Driven, Ended, Next, Played, Read, Refusal, State, Step, Tape, Write, Written};
use newtype::{Newtype, Wrapping};
use pipeline::Measure;

use crate::failure::Failure;
use crate::kills::{Binary, BinaryName, Mutant, Package, Reach};
use crate::named::{File, Row};

#[derive(Debug)]
struct Selection {
    names: Text,
    output: Text,
    answer: Answer,
}

#[derive(State, Debug)]
#[state(to = Gathered, by = Gathering::gathered)]
struct Gathering {
    #[asks]
    read: Read,
    file: File,
    plan: Plan,
    read_so_far: Vec<Result<Text, Failure>>,
}

#[derive(Next, Debug)]
enum Gathered {
    Gathering(Gathering),
    Writing(Writing),
    Ended(Ended<Result<Answer, Failure>>),
}

#[derive(State, Debug)]
#[state(to = Step<Appending, Result<Answer, Failure>>, by = Writing::written)]
struct Writing {
    #[asks]
    write: Write,
    append: Append,
    plan: Plan,
    answer: Answer,
}

#[derive(State, Debug)]
#[state(to = Ended<Result<Answer, Failure>>, by = Appending::appended)]
struct Appending {
    #[asks]
    append: Append,
    plan: Plan,
    answer: Answer,
}

#[derive(Clone, Debug)]
pub struct Plan {
    workspace: File,
    diff: File,
    changed: File,
    reach: File,
    unselected: File,
    output: File,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize)]
struct Listed {
    name: Mutant,
    file: File,
}

pipeline::measured! {
    #[derive(Debug)]
    struct Partition {
        selected: Vec<Listed>,
        unselected: Vec<Listed>,
    }
}

#[derive(Newtype, Clone, Copy, Debug)]
struct Shards(usize);

#[derive(Newtype, Clone, Copy, Debug)]
struct Tally(usize);

#[derive(Newtype, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Root(Location);

#[derive(Newtype, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Key(String);

#[derive(Debug)]
struct Changed {
    tested: BTreeSet<Root>,
    binaries: BTreeSet<Binary>,
    scope: Scope,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Scope {
    Every,
    Reached,
}

#[derive(Debug, Default)]
struct Killers(BTreeMap<Key, BTreeSet<Binary>>);

#[derive(Debug)]
struct Selecting<'plan> {
    in_diff: &'plan BTreeSet<Mutant>,
    changed: &'plan Changed,
    killers: &'plan Killers,
}

#[derive(Debug)]
struct Planned<'plan> {
    changed: &'plan Changed,
    selected: &'plan [Listed],
    count: Tally,
    in_diff: &'plan BTreeSet<Mutant>,
    shards: Shards,
}

impl Plan {
    const PER_SHARD: usize = 120;

    pub(crate) fn new([workspace, diff, changed, reach, unselected, output]: [File; 6]) -> Plan {
        Plan { workspace, diff, changed, reach, unselected, output }
    }

    pub(crate) fn played(self, tape: Tape<'_>) -> Played<Result<Answer, Failure>> {
        let read = Read(self.workspace.asked());
        Gathering { read, file: self.workspace.clone(), plan: self, read_so_far: Vec::new() }.driven(tape)
    }

    fn inputs(&self) -> [&File; 4] {
        [&self.workspace, &self.diff, &self.changed, &self.reach]
    }

    fn selection(texts: Vec<Result<Text, Failure>>) -> Result<Selection, Failure> {
        let [listed, diff, numstat, reach] =
            <[Result<Text, Failure>; 4]>::try_from(texts).map_err(|_unread| Failure::Usage)?;
        let workspace = Listed::all(&listed?)?;
        let in_diff: BTreeSet<Mutant> = Listed::all(&diff?)?.into_iter().map(|mutant| mutant.name).collect();
        let reached = reach?;
        let killers = Killers::from(&Json::first::<Reach>(reached.read()).unwrap_or_else(|| Ok(Reach::default()))?);
        let changed = Changed::read(&numstat?, &killers)?;
        let count = Tally(workspace.len());
        let selecting = Selecting { in_diff: &in_diff, changed: &changed, killers: &killers };
        let Partition { selected, unselected } =
            Partition::total(workspace.into_iter().map(|mutant| selecting.parted(mutant)));
        let shards = Shards(selected.len().div_ceil(Plan::PER_SHARD).max(1));
        let names = Text::new(unselected.iter().flat_map(|mutant| [mutant.name.inner().as_str(), "\n"]).collect());
        let output = Text::new(Shown::said(shards.output()?).read().to_owned());
        let planned = Planned { changed: &changed, selected: &selected, count, in_diff: &in_diff, shards };
        let [scope, plan] = planned.annotations();
        let answer = Answer::new(ExitCode::SUCCESS).showing(scope).showing(plan);
        Ok(Selection { names, output, answer })
    }
}

impl Gathering {
    fn gathered(self, answered: Result<Text, Refusal>) -> Gathered {
        let Gathering { file, plan, read_so_far, .. } = self;
        let text = answered.map_err(|said| Failure::Unreadable { path: file, said });
        let texts: Vec<Result<Text, Failure>> = read_so_far.into_iter().chain([text]).collect();
        let following = plan.inputs().get(texts.len()).map(|next| (*next).clone());
        match following {
            Some(next) => {
                Gathered::Gathering(Gathering { read: Read(next.asked()), file: next, plan, read_so_far: texts })
            }
            None => match Plan::selection(texts) {
                Ok(Selection { names, output, answer }) => {
                    let write = Write(plan.unselected.asked(), names);
                    let append = Append(plan.output.asked(), output);
                    Gathered::Writing(Writing { write, append, plan, answer })
                }
                Err(failure) => Gathered::Ended(Ended(Err(failure))),
            },
        }
    }
}

impl Writing {
    fn written(self, written: Result<Written, Refusal>) -> Step<Appending, Result<Answer, Failure>> {
        let Writing { append, plan, answer, .. } = self;
        match written {
            Ok(Written) => Step::Next(Appending { append, plan, answer }),
            Err(said) => Step::Ended(Ended(Err(Failure::Unwritable { path: plan.unselected, said }))),
        }
    }
}

impl Appending {
    fn appended(self, appended: Result<Written, Refusal>) -> Ended<Result<Answer, Failure>> {
        let Appending { plan, answer, .. } = self;
        Ended(appended.map(|Written| answer).map_err(|said| Failure::Unwritable { path: plan.output, said }))
    }
}

impl Listed {
    fn all(text: &Text) -> Result<Vec<Listed>, Failure> {
        Ok(Json::first(text.read()).unwrap_or_else(|| Ok(Vec::new()))?)
    }
}

impl Selecting<'_> {
    fn parted(&self, mutant: Listed) -> Partition {
        let reached = match self.killers.of(&mutant.name) {
            Some(killers) => killers.iter().any(|binary| self.changed.binaries.contains(binary)),
            None => self.changed.tested.iter().any(|root| mutant.file.inner().under(&root.0).is_some()),
        };
        if self.changed.scope == Scope::Every || self.in_diff.contains(&mutant.name) || reached {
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
        Killers(edges.fold(BTreeMap::new(), |mut killers: BTreeMap<Key, BTreeSet<Binary>>, (key, binary)| {
            killers.entry(key).or_default().insert(binary);
            killers
        }))
    }
}

impl Changed {
    const TESTS: &'static str = "tests";
    const SOURCE: &'static str = "rs";
    const HARNESS: [&'static str; 5] = [
        ".cargo/mutants.toml",
        ".github/workflows/mutants.yml",
        "crates/ci/src/mutants.rs",
        "crates/test-failure/",
        "Cargo.lock",
    ];

    fn read(numstat: &Text, killers: &Killers) -> Result<Changed, Failure> {
        let paths: Vec<Location> = Lines::from(numstat.read())
            .into_iter()
            .map(|line| match Fields::from(line.as_str()).as_ref() {
                [_, _, path] => Ok(Location::from(path.as_str())),
                _ => Err(Failure::Numstat(Row::new(line))),
            })
            .collect::<Result<_, Failure>>()?;
        let held = paths
            .iter()
            .any(|path| Changed::HARNESS.iter().any(|harness| path.under(&Location::from(*harness)).is_some()));
        let scope = if held { Scope::Every } else { Scope::Reached };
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
        Ok(Changed { tested: tested.into_iter().map(|(root, _binary)| root).collect(), binaries, scope })
    }
}

impl fmt::Display for Changed {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.scope {
            Scope::Every => {
                write!(formatter, "mutants: the test harness or the mutants plan changed, so every one reruns")
            }
            Scope::Reached => {
                write!(formatter, "mutants: tests changed in [")?;
                self.tested.iter().enumerate().try_for_each(|(at, root)| {
                    let comma = if at == 0 { "" } else { ", " };
                    write!(formatter, "{comma}{}", root.0.display())
                })?;
                write!(formatter, "], reaching the mutants of [")?;
                self.binaries.iter().enumerate().try_for_each(|(at, binary)| {
                    let comma = if at == 0 { "" } else { ", " };
                    write!(formatter, "{comma}{}/{}", binary.package(), binary.name())
                })?;
                write!(formatter, "]")
            }
        }
    }
}

impl fmt::Display for Shards {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "[")?;
        (0..self.0).try_for_each(|index| {
            let comma = if index == 0 { "" } else { "," };
            write!(formatter, "{comma}{index}")
        })?;
        write!(formatter, "]")
    }
}

impl Shards {
    const OUTPUT: &'static str = "shards";

    fn output(self) -> Result<StepOutput, Failure> {
        let value = OutputValue::try_new(self.to_string()).map_err(Failure::Unassigned)?;
        let name = OutputName::try_new(String::from(Shards::OUTPUT)).map_err(Failure::Unassigned)?;
        Ok(StepOutput::new(name, value))
    }
}

impl Planned<'_> {
    fn annotations(&self) -> [Annotation; 2] {
        let Planned { changed, selected, count, in_diff, shards } = self;
        let planned = format!(
            "mutants: {} of {} selected, {} in the diff, the rest carried forward as killed; in {} shards",
            selected.len(),
            count.0,
            in_diff.len(),
            shards.0
        );
        [changed.to_string(), planned].map(|said| Annotation::new(Level::Notice, Message::new(said)))
    }
}
