use std::ffi::OsString;
use std::path::PathBuf;
use std::process::ExitCode;

use console_ports::Answer;
use dispatch_ports::Ran;
use grammar::lines::Lines;
use machine::{Driven, Ended, Next, Played, Read, Refusal, Spawn, Spawned, State, Step, Tape};
use pipeline::Verdict;
use timer_ports::Wall;

use crate::failure::Failure;
use crate::limits::{Stage, Took};

#[derive(Clone, Debug)]
pub struct Timed {
    limits: PathBuf,
    stage: String,
    since: Option<PathBuf>,
    program: String,
    arguments: Vec<String>,
}

#[derive(State, Debug)]
#[state(to = Step<Spawning, Result<Answer, Failure>>, by = Limiting::limited)]
struct Limiting {
    #[asks]
    limits: Read,
    timed: Timed,
}

#[derive(State, Debug)]
#[state(to = Finished, by = Spawning::spawned)]
struct Spawning {
    #[asks]
    spawn: Spawn,
    timed: Timed,
    limit: Stage,
}

#[derive(Next, Debug)]
enum Finished {
    Marking(Marking),
    Ended(Ended<Result<Answer, Failure>>),
}

#[derive(State, Debug)]
#[state(to = Ended<Result<Answer, Failure>>, by = Marking::marked)]
struct Marking {
    #[asks]
    mark: Read,
    timed: Timed,
    limit: Stage,
    ran: Ran,
    ended: Wall,
}

impl Timed {
    const CURRENT: &'static str = ".";

    pub(crate) fn new(
        [limits, stage]: [&OsString; 2],
        since: Option<&OsString>,
        program: &OsString,
        arguments: &[OsString],
    ) -> Timed {
        Timed {
            limits: PathBuf::from(limits),
            stage: stage.to_string_lossy().into_owned(),
            since: since.map(PathBuf::from),
            program: program.to_string_lossy().into_owned(),
            arguments: arguments.iter().map(|argument| argument.to_string_lossy().into_owned()).collect(),
        }
    }

    pub(crate) fn played(self, tape: Tape<'_>) -> Played<Result<Answer, Failure>> {
        Limiting { limits: Read(self.limits.clone()), timed: self }.driven(tape)
    }

    fn judged(&self, limit: &Stage, ran: &Ran, spent: Took) -> Result<Answer, Failure> {
        let verdict = limit.judged(spent)?;
        let (stage, warn, block) = (&self.stage, limit.warn, limit.block);
        let succeeded = matches!(ran, Ran::Succeeded(_));
        let failed = (!succeeded).then(|| format!("::error::{stage} failed\n"));
        let judged = match verdict {
            Verdict::Within => format!("{stage}: within warn {warn} s and block {block} s, took {spent}\n"),
            Verdict::Warned => {
                format!("::warning::{stage}: above warn {warn} s, within block {block} s, took {spent}\n")
            }
            Verdict::Over => format!("::error::{stage}: above block {block} s, took {spent}\n"),
        };
        let passed = succeeded && verdict != Verdict::Over;
        let code = if passed { ExitCode::SUCCESS } else { ExitCode::FAILURE };
        Ok(Answer::new(code).showing(failed.unwrap_or_default()).showing(judged))
    }
}

impl Limiting {
    fn limited(self, read: Result<String, Refusal>) -> Step<Spawning, Result<Answer, Failure>> {
        let Limiting { limits, timed } = self;
        let limited = read
            .map_err(|said| Failure::Unreadable { path: limits.0, said })
            .and_then(|text| Stage::read(&text, &timed.stage));
        match limited {
            Ok(limit) => {
                let directory = PathBuf::from(Timed::CURRENT);
                let spawn = Spawn { program: timed.program.clone(), arguments: timed.arguments.clone(), directory };
                Step::Next(Spawning { spawn, timed, limit })
            }
            Err(failure) => Step::Ended(Ended(Err(failure))),
        }
    }
}

impl Spawning {
    fn spawned(self, spawned: Spawned) -> Finished {
        let Spawning { timed, limit, .. } = self;
        let Spawned { ran: finished, took, ended } = spawned;
        match (finished, timed.since.clone()) {
            (Err(said), _) => Finished::Ended(Ended(Err(Failure::Unstarted { program: timed.program, said }))),
            (Ok(ran), Some(mark)) => Finished::Marking(Marking { mark: Read(mark), timed, limit, ran, ended }),
            (Ok(ran), None) => Finished::Ended(Ended(timed.judged(&limit, &ran, Took::from(took)))),
        }
    }
}

impl Marking {
    fn marked(self, read: Result<String, Refusal>) -> Ended<Result<Answer, Failure>> {
        let Marking { mark, timed, limit, ran, ended } = self;
        let unmarked = || Failure::Unmarked(mark.0.clone());
        let started = read.map_err(|said| Failure::Unreadable { path: mark.0.clone(), said }).and_then(|text| {
            let first = Lines::from(text.as_str()).into_iter().next().unwrap_or_default();
            let seconds = first.parse::<f64>().map_err(|_unparsed| unmarked())?;
            Wall::from_seconds(seconds).filter(|start| *start <= ended).ok_or_else(unmarked)
        });
        Ended(started.and_then(|start| timed.judged(&limit, &ran, Took::from(ended.since(start)))))
    }
}
