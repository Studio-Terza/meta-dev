use std::collections::{BTreeMap, BTreeSet};

use console_ports::{Answer, Argument};
use dispatch_ports::Ran;
use file_ports::{Location, Text};
use grammar::lines::Lines;
use json_ports::{Json, Switch};
use machine::{Answerer, Driven, Ended, Played, Read, Refusal, Spawn, Spawned, Tape};
use machine_derive::{Driven, State};
use pipeline::Measure;
use timer_ports::Elapsed;

use crate::budgets::Measured;
use crate::cone::{Crate, Metadata};
use crate::failure::Failure;
use crate::limits::Stage;
use crate::named::{Argued, File, StageName};
use crate::timed::Unfinished;

#[derive(Clone, Debug)]
pub struct Suites {
    limits: File,
    metadata: File,
    artifacts: File,
    cone: BTreeSet<Crate>,
}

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
    stages: BTreeMap<StageName, Stage>,
    suites: Vec<Suite>,
    spent: BTreeMap<Crate, Elapsed>,
    failed: Vec<StageName>,
}

#[derive(Driven, Debug)]
enum Gathered {
    Spawning(Spawning),
    Ended(Ended<Result<Answer, Failure>>),
}

#[derive(State, Debug)]
#[state(Next = Gathered, by = Suites::reading)]
struct Reading {
    #[asks]
    reads: Vec<Read>,
    files: Vec<File>,
    suites: Suites,
}

#[derive(State, Debug)]
#[state(Next = Gathered, by = Suites::spawning)]
struct Spawning {
    #[asks]
    spawn: Spawn,
    suite: Suite,
    running: Running,
}

impl Argued for Suites {
    fn argued(given: &[Argument]) -> Option<Suites> {
        let [limits, metadata, artifacts, cone @ ..] = given else { return None };
        Some(Suites {
            limits: File::from(limits),
            metadata: File::from(metadata),
            artifacts: File::from(artifacts),
            cone: cone.iter().map(|named| Crate::new(Text::told(named))).collect(),
        })
    }
}

impl Suites {
    pub(crate) fn played<A: Answerer>(self, tape: Tape<A>) -> Played<Result<Answer, Failure>> {
        let files = [&self.limits, &self.metadata, &self.artifacts].map(File::clone).to_vec();
        Reading { reads: File::reads(&files), files, suites: self }.driven(tape)
    }

    fn running(&self, texts: &[Text]) -> Result<Running, Failure> {
        let [limits, metadata, artifacts] = texts else { return Err(Failure::Usage) };
        let stages = Stage::read_all(limits)?;
        let manifests = Metadata::read(metadata)?.manifests();
        let messages = Lines::from(artifacts)
            .into_iter()
            .map(|line| Json::read(&line))
            .collect::<Result<Vec<Emitted>, _>>()
            .map_err(Failure::Artifacts)?;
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
            .filter(|suite| self.cone.contains(&suite.name))
            .collect();
        Ok(Running { stages, suites, spent: BTreeMap::new(), failed: Vec::new() })
    }

    fn reading(state: Reading, read: Vec<Result<Text, Refusal>>) -> Gathered {
        let Reading { files, suites, .. } = state;
        match File::texts(files, read).and_then(|texts| suites.running(&texts)) {
            Ok(running) => running.following(),
            Err(failure) => Gathered::Ended(Ended(Err(failure))),
        }
    }

    fn spawning(state: Spawning, spawned: Spawned) -> Gathered {
        let Spawning { suite, running, .. } = state;
        let Spawned { ran, took, .. } = spawned;
        let program = Text::told(&suite.executable);
        match ran {
            Ok(finished) => running.ran(&suite, &finished, took).following(),
            Err(said) => Gathered::Ended(Ended(Err(Failure::Unstarted { program, said }))),
        }
    }
}

impl Running {
    fn following(self) -> Gathered {
        let Running { stages, mut suites, spent, failed } = self;
        let Some(suite) = suites.pop() else {
            let unfinished = failed.iter().map(|stage| Unfinished::new(stage).annotation()).collect();
            return Gathered::Ended(Ended(Ok(Measured::Test.answered(&stages, spent, unfinished))));
        };
        let spawn = Spawn {
            program: Text::told(&suite.executable),
            arguments: Vec::new(),
            directory: File::new(suite.directory.clone()).asked(),
        };
        Gathered::Spawning(Spawning { spawn, suite, running: Running { stages, suites, spent, failed } })
    }

    fn ran(self, suite: &Suite, ran: &Ran, took: Elapsed) -> Running {
        let Running { stages, suites, spent: earlier, failed: before } = self;
        let spent = earlier.joined(BTreeMap::from([(suite.name.clone(), took)]));
        let failed = match ran {
            Ran::Succeeded(_) => before,
            Ran::Failed(..) | Ran::Overdue => before.into_iter().chain([Measured::Test.stage(&suite.name)]).collect(),
        };
        Running { stages, suites, spent, failed }
    }
}
