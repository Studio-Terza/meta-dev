use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::fmt;
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;

use console_ports::Answer;
use grammar::Grammar;
use grammar::lines::{Fields, Lines};
use grammar::mutant::MutantName;
use json_ports::Json;
use machine::{Append, Driven, Ended, Next, Played, Read, Refusal, State, Step, Tape, Write, Written};
use pipeline::Measure;

use crate::failure::Failure;
use crate::kills::Reach;

#[derive(Clone, Debug)]
pub struct Plan {
    workspace: PathBuf,
    diff: PathBuf,
    changed: PathBuf,
    reach: PathBuf,
    unselected: PathBuf,
    output: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize)]
struct Mutant {
    name: String,
    file: String,
}

pipeline::measured! {
    #[derive(Debug)]
    struct Partition {
        selected: Vec<Mutant>,
        unselected: Vec<Mutant>,
    }
}

#[derive(Debug)]
struct Shards(usize);

#[derive(Debug)]
struct Selection {
    names: String,
    shards: Shards,
    answer: Answer,
}

#[derive(State, Debug)]
#[state(to = Gathered, by = Gathering::gathered)]
struct Gathering {
    #[asks]
    read: Read,
    plan: Plan,
    read_so_far: Vec<Result<String, Failure>>,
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
    answer: Answer,
}

#[derive(State, Debug)]
#[state(to = Ended<Result<Answer, Failure>>, by = Appending::appended)]
struct Appending {
    #[asks]
    append: Append,
    answer: Answer,
}

#[derive(Debug)]
struct Changed {
    tested: BTreeSet<PathBuf>,
    binaries: BTreeSet<[String; 2]>,
    scope: Scope,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Scope {
    Every,
    Reached,
}

#[derive(Debug, Default)]
struct Killers(BTreeMap<String, BTreeSet<[String; 2]>>);

#[derive(Debug)]
struct Selecting<'plan> {
    in_diff: &'plan BTreeSet<String>,
    changed: &'plan Changed,
    killers: &'plan Killers,
}

impl Plan {
    const PER_SHARD: usize = 120;

    pub(crate) fn new([workspace, diff, changed, reach, unselected, output]: [PathBuf; 6]) -> Plan {
        Plan { workspace, diff, changed, reach, unselected, output }
    }

    pub(crate) fn played(self, tape: Tape<'_>) -> Played<Result<Answer, Failure>> {
        Gathering { read: Read(self.workspace.clone()), plan: self, read_so_far: Vec::new() }.driven(tape)
    }

    fn inputs(&self) -> [&PathBuf; 4] {
        [&self.workspace, &self.diff, &self.changed, &self.reach]
    }

    fn selection(texts: Vec<Result<String, Failure>>) -> Result<Selection, Failure> {
        let [listed, diff, numstat, reach] =
            <[Result<String, Failure>; 4]>::try_from(texts).map_err(|_unread| Failure::Usage)?;
        let workspace = Mutant::listed(&listed?)?;
        let in_diff: BTreeSet<String> = Mutant::listed(&diff?)?.into_iter().map(|mutant| mutant.name).collect();
        let killers = Killers::from(&Json::first::<Reach>(&reach?).unwrap_or_else(|| Ok(Reach::default()))?);
        let changed = Changed::read(&numstat?, &killers)?;
        let count = workspace.len();
        let selecting = Selecting { in_diff: &in_diff, changed: &changed, killers: &killers };
        let Partition { selected, unselected } =
            Partition::total(workspace.into_iter().map(|mutant| selecting.parted(mutant)));
        let shards = Shards(selected.len().div_ceil(Plan::PER_SHARD).max(1));
        let names: String = unselected.iter().map(|mutant| [mutant.name.as_str(), "\n"].concat()).collect();
        let answer = Answer::new(ExitCode::SUCCESS).showing(format_args!(
            "{changed}mutants: {} of {count} selected, {} in the diff, the rest carried forward as killed; in {} shards\n",
            selected.len(),
            in_diff.len(),
            shards.0
        ));
        Ok(Selection { names, shards, answer })
    }
}

impl Gathering {
    fn gathered(self, answered: Result<String, Refusal>) -> Gathered {
        let Gathering { read: asked, plan, read_so_far } = self;
        let text = answered.map_err(|said| Failure::Unreadable { path: asked.0, said });
        let texts: Vec<Result<String, Failure>> = read_so_far.into_iter().chain([text]).collect();
        let following = plan.inputs().get(texts.len()).map(|path| Read((*path).clone()));
        match following {
            Some(read) => Gathered::Gathering(Gathering { read, plan, read_so_far: texts }),
            None => match Plan::selection(texts) {
                Ok(Selection { names, shards, answer }) => {
                    let write = Write(plan.unselected, names);
                    let append = Append(plan.output, format!("shards={shards}\n"));
                    Gathered::Writing(Writing { write, append, answer })
                }
                Err(failure) => Gathered::Ended(Ended(Err(failure))),
            },
        }
    }
}

impl Writing {
    fn written(self, written: Result<Written, Refusal>) -> Step<Appending, Result<Answer, Failure>> {
        let Writing { write, append, answer } = self;
        match written {
            Ok(Written) => Step::Next(Appending { append, answer }),
            Err(said) => Step::Ended(Ended(Err(Failure::Unwritable { path: write.0, said }))),
        }
    }
}

impl Appending {
    fn appended(self, appended: Result<Written, Refusal>) -> Ended<Result<Answer, Failure>> {
        let Appending { append, answer } = self;
        Ended(appended.map(|Written| answer).map_err(|said| Failure::Unwritable { path: append.0, said }))
    }
}

impl Mutant {
    fn listed(text: &str) -> Result<Vec<Mutant>, Failure> {
        Ok(Json::first(text).unwrap_or_else(|| Ok(Vec::new()))?)
    }
}

impl Selecting<'_> {
    fn parted(&self, mutant: Mutant) -> Partition {
        let file = Path::new(&mutant.file);
        let reached = match self.killers.of(&mutant.name) {
            Some(killers) => killers.iter().any(|binary| self.changed.binaries.contains(binary)),
            None => self.changed.tested.iter().any(|root| file.starts_with(root)),
        };
        if self.changed.scope == Scope::Every || self.in_diff.contains(&mutant.name) || reached {
            Partition { selected: vec![mutant], unselected: Vec::new() }
        } else {
            Partition { selected: Vec::new(), unselected: vec![mutant] }
        }
    }
}

impl Killers {
    fn key(name: &str) -> String {
        MutantName::read(name).map_or_else(|| name.to_owned(), |read| [read.file, ":", read.said].concat())
    }

    fn of(&self, name: &str) -> Option<&BTreeSet<[String; 2]>> {
        self.0.get(&Killers::key(name))
    }

    fn packaged(&self, package: &str) -> BTreeSet<[String; 2]> {
        self.0.values().flatten().filter(|[owner, _binary]| owner == package).cloned().collect()
    }
}

impl From<&Reach> for Killers {
    fn from(reach: &Reach) -> Killers {
        let edges = reach.rows().flat_map(|row| {
            let binary = row.test().binary().map(str::to_owned);
            row.killed().iter().map(move |mutant| (Killers::key(mutant.as_ref()), binary.clone()))
        });
        Killers(edges.fold(BTreeMap::new(), |mut killers: BTreeMap<String, BTreeSet<[String; 2]>>, (key, binary)| {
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

    fn read(numstat: &str, killers: &Killers) -> Result<Changed, Failure> {
        let paths: Vec<PathBuf> = Lines::from(numstat)
            .into_iter()
            .map(|line| match Fields::from(line.as_str()).as_ref() {
                [_, _, path] => Ok(PathBuf::from(path)),
                _ => Err(Failure::Numstat(line)),
            })
            .collect::<Result<_, Failure>>()?;
        let held = paths.iter().any(|path| Changed::HARNESS.iter().any(|harness| path.starts_with(harness)));
        let scope = if held { Scope::Every } else { Scope::Reached };
        let tests = Component::Normal(Changed::TESTS.as_ref());
        let tested: Vec<(PathBuf, Option<String>)> = paths
            .iter()
            .filter(|path| path.components().any(|part| part == tests))
            .map(|path| {
                let root: PathBuf = path.components().take_while(|part| *part != tests).collect();
                let below = path.components().skip_while(|part| *part != tests).nth(1);
                let named = below.map(|part| Path::new(part.as_os_str()));
                let binary = named.map(|first| {
                    let source = first.extension() == Some(OsStr::new(Changed::SOURCE));
                    let stem = if source { first.file_stem().unwrap_or_default() } else { first.as_os_str() };
                    stem.to_string_lossy().into_owned()
                });
                (root, binary)
            })
            .collect();
        let binaries = tested
            .iter()
            .flat_map(|(root, binary)| {
                let package = root.file_name().unwrap_or_default().to_string_lossy().into_owned();
                let all = killers.packaged(&package);
                let named = binary.as_ref().map(|name| [package.clone(), name.clone()]);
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
        let crates: Vec<String> = self.tested.iter().map(|path| path.display().to_string()).collect();
        let binaries: Vec<String> =
            self.binaries.iter().map(|[package, binary]| format!("{package}/{binary}")).collect();
        match self.scope {
            Scope::Every => {
                writeln!(formatter, "mutants: the test harness or the mutants plan changed, so every one reruns")
            }
            Scope::Reached => writeln!(
                formatter,
                "mutants: tests changed in [{}], reaching the mutants of [{}]",
                crates.join(", "),
                binaries.join(", ")
            ),
        }
    }
}

impl fmt::Display for Shards {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let indices: Vec<String> = (0..self.0).map(|index| index.to_string()).collect();
        write!(formatter, "[{}]", indices.join(","))
    }
}
