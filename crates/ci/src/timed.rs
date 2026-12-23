use console_ports::{Answer, Argument, Exit};
use dispatch_ports::Ran;
use file_ports::{Location, Part, Text};
use github_ports::{Annotation, Level, Message};
use grammar::lines::Lines;
use machine::{Answerer, Driven, Ended, Played, Read, Refusal, Spawn, Spawned, Step, Tape};
use machine_derive::{Driven, State};
use pipeline::Verdict;
use timer_ports::{Elapsed, Wall};

use crate::failure::Failure;
use crate::limits::Stage;
use crate::named::{Argued, File, StageName};

#[derive(Clone, Debug)]
pub struct Timed {
    limits: File,
    stage: StageName,
    since: Option<File>,
    program: Text,
    arguments: Vec<Text>,
}

#[derive(strum::EnumString, Clone, Copy, Debug, PartialEq, Eq)]
enum Since {
    #[strum(serialize = "--since")]
    Mark,
}

#[derive(derive_more::Display, Debug)]
enum Blocking {
    #[display("none, so it reports only")]
    Never,
    #[display("{_0} s")]
    Above(Elapsed),
}

#[derive(derive_more::Display, Debug)]
enum Standing {
    #[display("within warn {warn} s and block {block}")]
    Within { warn: Elapsed, block: Blocking },
    #[display("above warn {warn} s, within block {block}")]
    Warned { warn: Elapsed, block: Blocking },
    #[display("above block {_0}")]
    Over(Blocking),
    #[display("the limits hold no budget for it")]
    Unlimited,
}

#[derive(derive_more::Display, Debug)]
#[display("{stage}: {standing}, took {spent} s")]
pub(crate) struct Judged<'timed> {
    stage: &'timed StageName,
    standing: Standing,
    spent: Elapsed,
}

#[derive(derive_more::Display, Debug)]
#[display("{_0} failed")]
pub(crate) struct Unfinished<'timed>(&'timed StageName);

#[derive(Driven, Debug)]
enum Finished {
    Marking(Marking),
    Ended(Ended<Result<Answer, Failure>>),
}

#[derive(State, Debug)]
#[state(Next = Step<Spawning, Result<Answer, Failure>>, by = Timed::limiting)]
struct Limiting {
    #[asks]
    limits: Read,
    timed: Timed,
}

#[derive(State, Debug)]
#[state(Next = Finished, by = Timed::spawning)]
struct Spawning {
    #[asks]
    spawn: Spawn,
    timed: Timed,
    limit: Stage,
}

#[derive(State, Debug)]
#[state(Next = Ended<Result<Answer, Failure>>, by = Timed::marking)]
struct Marking {
    #[asks]
    mark: Read,
    file: File,
    timed: Timed,
    limit: Stage,
    ran: Ran,
    ended: Wall,
}

impl Argued for Timed {
    fn argued(given: &[Argument]) -> Option<Timed> {
        let [limits, stage, rest @ ..] = given else { return None };
        let (since, spoken) = match rest {
            [flag, mark, spoken @ ..] if flag.named() == Some(Since::Mark) => (Some(File::from(mark)), spoken),
            spoken => (None, spoken),
        };
        let (program, arguments) = spoken.split_first()?;
        Some(Timed {
            limits: File::from(limits),
            stage: StageName::new(Text::told(stage)),
            since,
            program: Text::told(program),
            arguments: arguments.iter().map(Text::told).collect(),
        })
    }
}

impl Timed {
    pub(crate) fn played<A: Answerer>(self, tape: Tape<A>) -> Played<Result<Answer, Failure>> {
        Limiting { limits: Read(self.limits.asked()), timed: self }.driven(tape)
    }

    fn judged(&self, limit: &Stage, ran: &Ran, spent: Elapsed) -> Answer {
        let judged = Judged::new(&self.stage, Some(limit), spent);
        match ran {
            Ran::Succeeded(_) => Answer::from(judged.exit()).showing(judged.annotation()),
            Ran::Failed(..) | Ran::Overdue => {
                Answer::from(Exit::Failed).showing(Unfinished(&self.stage).annotation()).showing(judged.annotation())
            }
        }
    }

    fn limiting(state: Limiting, read: Result<Text, Refusal>) -> Step<Spawning, Result<Answer, Failure>> {
        let Limiting { timed, .. } = state;
        let limited = read
            .map_err(|said| Failure::Unreadable { path: timed.limits.clone(), said })
            .and_then(|text| Stage::read(&text, &timed.stage));
        match limited {
            Ok(limit) => {
                let spawn = Spawn {
                    program: timed.program.clone(),
                    arguments: timed.arguments.clone(),
                    directory: File::new(Location::from(Part::Current)).asked(),
                };
                Step::Next(Spawning { spawn, timed, limit })
            }
            Err(failure) => Step::Ended(Ended(Err(failure))),
        }
    }

    fn spawning(state: Spawning, spawned: Spawned) -> Finished {
        let Spawning { timed, limit, .. } = state;
        let Spawned { ran: finished, took, ended } = spawned;
        match (finished, timed.since.clone()) {
            (Err(said), _) => Finished::Ended(Ended(Err(Failure::Unstarted { program: timed.program, said }))),
            (Ok(ran), Some(mark)) => {
                Finished::Marking(Marking { mark: Read(mark.asked()), file: mark, timed, limit, ran, ended })
            }
            (Ok(ran), None) => Finished::Ended(Ended(Ok(timed.judged(&limit, &ran, took)))),
        }
    }

    fn marking(state: Marking, read: Result<Text, Refusal>) -> Ended<Result<Answer, Failure>> {
        let Marking { file, timed, limit, ran, ended, .. } = state;
        let unmarked = || Failure::Unmarked(file.clone());
        let started = read.map_err(|said| Failure::Unreadable { path: file.clone(), said }).and_then(|text| {
            let first = Lines::from(&text).into_iter().next().unwrap_or_default();
            let marked = first.as_ref().parse::<Elapsed>().map_err(|_unspanned| unmarked())?;
            let start = Wall::default().after(marked);
            (start <= ended).then_some(start).ok_or_else(unmarked)
        });
        Ended(started.map(|start| timed.judged(&limit, &ran, ended.since(start))))
    }
}

impl Unfinished<'_> {
    pub(crate) fn new(stage: &StageName) -> Unfinished<'_> {
        Unfinished(stage)
    }

    pub(crate) fn annotation(&self) -> Annotation {
        Annotation::new(Level::Error, Message::told(self))
    }
}

impl Judged<'_> {
    pub(crate) fn new<'timed>(stage: &'timed StageName, limit: Option<&Stage>, spent: Elapsed) -> Judged<'timed> {
        let standing = limit.map_or(Standing::Unlimited, |held| {
            let warn = held.warn;
            let block = held.block.map_or(Blocking::Never, Blocking::Above);
            match held.judged(spent) {
                Verdict::Within => Standing::Within { warn, block },
                Verdict::Warned => Standing::Warned { warn, block },
                Verdict::Over => Standing::Over(block),
            }
        });
        Judged { stage, standing, spent }
    }

    pub(crate) fn exit(&self) -> Exit {
        match self.standing {
            Standing::Within { .. } | Standing::Warned { .. } => Exit::Clean,
            Standing::Over(_) | Standing::Unlimited => Exit::Failed,
        }
    }

    pub(crate) fn annotation(&self) -> Annotation {
        let level = match self.standing {
            Standing::Within { .. } => Level::Notice,
            Standing::Warned { .. } => Level::Warning,
            Standing::Over(_) | Standing::Unlimited => Level::Error,
        };
        Annotation::new(level, Message::told(self))
    }
}
