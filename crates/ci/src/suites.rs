use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use console_ports::{Answer, Argument};
use file_ports::Location;
use grammar::Grammar;
use grammar::lines::Lines;
use json_derive::Foreign;
use json_ports::{Json, Switch};
use machine::{Asking, Ended, Exit, File, FileOf, Request, Spawn, Spawned, State};
use machine_derive::{Asking, Next};
use newtype::Newtype;
use pipeline::Measure;

use crate::budgets::{Budgets, Measured};
use crate::cone::{Crate, Metadata};
use crate::failure::Failure;
use crate::limits::Limits;
use crate::named::{Program, StageName};
use crate::timed::Unfinished;

#[derive(Asking, Debug)]
pub(crate) struct Suites {
    #[asks]
    limits: FileOf<Limits>,
    #[asks]
    metadata: FileOf<Metadata>,
    #[asks]
    artifacts: FileOf<Artifacts>,
    cone: BTreeSet<Crate>,
}

#[derive(Foreign, Debug)]
pub(crate) struct Artifacts(Vec<Emitted>);

#[derive(Debug, serde::Deserialize)]
#[serde(tag = "reason", rename_all = "kebab-case")]
enum Emitted {
    CompilerArtifact(Artifact),
    #[serde(other)]
    Other,
}

#[derive(Debug, serde::Deserialize)]
struct Artifact {
    manifest_path: Location,
    executable: Option<Location>,
    profile: Profile,
}

#[derive(Debug, serde::Deserialize)]
struct Profile {
    test: Switch,
}

#[derive(Clone, Debug)]
struct Suite {
    name: Crate,
    executable: Location,
    directory: Location,
}

#[derive(Debug)]
struct Running {
    limits: Limits,
    suites: Vec<Suite>,
    spent: BTreeMap<Crate, Duration>,
    failed: Vec<StageName>,
}

#[derive(Next, Debug)]
pub(crate) enum Gathered {
    Spawning(Spawning),
    Ended(Ended<Result<Answer, Failure>>),
}

#[derive(Asking, Debug)]
pub(crate) struct Spawning {
    #[asks]
    spawn: Spawn,
    suite: Suite,
    running: Running,
}

impl Grammar for Artifacts {
    type Unread = Failure;

    fn parsed(text: &str) -> Result<Artifacts, Failure> {
        let messages = Lines::from(text).into_iter().map(|line| Json::read(&line));
        messages.collect::<Result<_, _>>().map(Artifacts).map_err(Failure::Artifacts)
    }
}

impl TryFrom<&[Argument]> for Suites {
    type Error = Failure;

    fn try_from(given: &[Argument]) -> Result<Suites, Failure> {
        let [limits, metadata, artifacts, cone @ ..] = given else { return Err(Failure::Usage) };
        Ok(Suites {
            limits: limits.into(),
            metadata: metadata.into(),
            artifacts: artifacts.into(),
            cone: cone.iter().map(Crate::from).collect(),
        })
    }
}

impl Running {
    fn read(cone: &BTreeSet<Crate>, read: <<Suites as Asking>::Asks as Request>::Answer) -> Result<Running, Failure> {
        let SuitesAsks { limits: limited, metadata, artifacts } = read;
        let limits = limited?;
        let manifests = metadata?.manifests();
        let Artifacts(messages) = artifacts?;
        let suites = messages
            .into_iter()
            .filter_map(|emitted| match emitted {
                Emitted::CompilerArtifact(artifact) if artifact.profile.test == Switch::On => {
                    let name = manifests.get(&artifact.manifest_path)?.clone();
                    let directory = artifact.manifest_path.parent()?;
                    Some(Suite { name, executable: artifact.executable?, directory })
                }
                Emitted::CompilerArtifact(_) | Emitted::Other => None,
            })
            .filter(|suite| cone.contains(&suite.name))
            .collect();
        Ok(Running { limits, suites, spent: BTreeMap::new(), failed: Vec::new() })
    }
}

impl State for Suites {
    type Next = Gathered;

    fn next(self, read: <Self::Asks as Request>::Answer) -> Gathered {
        match Running::read(&self.cone, read) {
            Ok(running) => running.following(),
            Err(failure) => Gathered::Ended(Ended::new(Err(failure))),
        }
    }
}

impl State for Spawning {
    type Next = Gathered;

    fn next(self, ran: <Self::Asks as Request>::Answer) -> Gathered {
        let Spawning { suite, running, .. } = self;
        let program = Program::new(suite.executable.display().to_string());
        match ran {
            Ok(spawned) => running.ran(&suite, &spawned).following(),
            Err(said) => Gathered::Ended(Ended::new(Err(Failure::Unstarted { program, said }))),
        }
    }
}

impl Running {
    fn following(self) -> Gathered {
        let Running { limits, mut suites, spent, failed } = self;
        let Some(suite) = suites.pop() else {
            let unfinished = failed.iter().map(|stage| Unfinished::new(stage).annotation()).collect();
            return Gathered::Ended(Ended::new(Budgets::answered(&limits, Measured::Test, spent, unfinished)));
        };
        let program = machine::Program::new(suite.executable.display().to_string());
        let spawn = Spawn::new(program, Vec::new(), File::new(suite.directory.clone()));
        Gathered::Spawning(Spawning { spawn, suite, running: Running { limits, suites, spent, failed } })
    }

    fn ran(self, suite: &Suite, spawned: &Spawned) -> Running {
        let Running { limits, suites, spent: earlier, failed: before } = self;
        let took = spawned.spent(None).map(|took| BTreeMap::from([(suite.name.clone(), Duration::from(took))]));
        let spent = earlier.joined(BTreeMap::total(took));
        let failed = match spawned.exit() {
            Exit::Passed => before,
            Exit::Failed => before.into_iter().chain([Measured::Test.stage(&suite.name)]).collect(),
        };
        Running { limits, suites, spent, failed }
    }
}
