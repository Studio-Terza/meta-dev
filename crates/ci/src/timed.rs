use std::process::ExitCode;

use console_ports::{Answer, Argument};
use file_ports::Location;
use github_ports::{Annotation, Level, Message};
use machine::{Boxed, Ended, Exit, File, FileOf, Request, Spawn, Spawned, State, Step, Unparsed};
use machine_derive::{Asking, Next};
use newtype::{Newtype, Wrapping};
use pipeline::{Measure, Verdict};
use timer_ports::{Elapsed, Wall};

use crate::failure::Failure;
use crate::limits::{Limits, Seconds, Stage, Took};
use crate::named::{Program, StageName, Word};

#[derive(Asking, Debug)]
pub(crate) struct Timed {
    #[asks]
    limits: FileOf<Limits>,
    stage: StageName,
    since: Option<FileOf<Seconds>>,
    program: Program,
    arguments: Vec<Word>,
}

#[derive(Debug)]
pub(crate) struct Unfinished<'timed>(&'timed StageName);

#[derive(Next, Debug)]
pub(crate) enum Finished {
    Marking(Boxed<Marking>),
    Ended(Ended<Result<Answer, Failure>>),
}

#[derive(Asking, Debug)]
pub(crate) struct Spawning {
    #[asks]
    spawn: Spawn,
    timed: Timed,
    limit: Stage,
}

#[derive(Asking, Debug)]
pub(crate) struct Marking {
    #[asks]
    mark: FileOf<Seconds>,
    timed: Timed,
    limit: Stage,
    spawned: Spawned,
}

impl TryFrom<&[Argument]> for Timed {
    type Error = Failure;

    fn try_from(given: &[Argument]) -> Result<Timed, Failure> {
        let [limits, stage, rest @ ..] = given else { return Err(Failure::Usage) };
        let (since, run) = match rest {
            [flag, mark, run @ ..] if !run.is_empty() && flag.as_os_str() == Timed::SINCE => (Some(mark.into()), run),
            run => (None, run),
        };
        let (program, arguments) = run.split_first().ok_or(Failure::Usage)?;
        Ok(Timed {
            limits: limits.into(),
            stage: stage.into(),
            since,
            program: program.into(),
            arguments: arguments.iter().map(Word::from).collect(),
        })
    }
}

impl Timed {
    const SINCE: &'static str = "--since";
    const CURRENT: &'static str = ".";

    fn spawn(&self) -> Spawn {
        let program = machine::Program::new(self.program.inner().clone());
        let arguments = self.arguments.iter().map(|argument| machine::Word::new(argument.inner().clone()));
        Spawn::new(program, arguments.collect(), File::new(Location::from(Timed::CURRENT)))
    }

    fn judged(&self, limit: &Stage, exit: Exit, spent: Elapsed) -> Result<Answer, Failure> {
        let took = Took::from(spent);
        let verdict = limit.judged(took)?;
        let unfinished = match exit {
            Exit::Passed => None,
            Exit::Failed => Some(Unfinished(&self.stage)),
        };
        let code = match (&unfinished, verdict) {
            (None, Verdict::Within | Verdict::Warned) => ExitCode::SUCCESS,
            (Some(_), _) | (None, Verdict::Over) => ExitCode::FAILURE,
        };
        let opened = Answer::new(code);
        let told = match unfinished {
            Some(failed) => opened.showing(failed.annotation()),
            None => opened,
        };
        Ok(told.showing(limit.annotated(&self.stage, verdict, took)))
    }
}

impl State for Timed {
    type Next = Step<Spawning, Result<Answer, Failure>>;

    fn next(self, read: <Self::Asks as Request>::Answer) -> Step<Spawning, Result<Answer, Failure>> {
        let limited = read.map_err(Failure::from).and_then(|limits| {
            limits.stage(&self.stage).cloned().ok_or_else(|| Failure::Unlimited(self.stage.clone()))
        });
        match limited {
            Ok(limit) => Step::Next(Spawning { spawn: self.spawn(), timed: self, limit }),
            Err(failure) => Step::Ended(Ended::new(Err(failure))),
        }
    }
}

impl State for Spawning {
    type Next = Finished;

    fn next(self, ran: <Self::Asks as Request>::Answer) -> Finished {
        let Spawning { timed, limit, .. } = self;
        match (ran, timed.since.clone()) {
            (Err(said), _) => Finished::Ended(Ended::new(Err(Failure::Unstarted { program: timed.program, said }))),
            (Ok(spawned), Some(mark)) => Finished::Marking(Boxed::new(Marking { mark, timed, limit, spawned })),
            (Ok(spawned), None) => {
                let spent = Elapsed::total(spawned.spent(None));
                Finished::Ended(Ended::new(timed.judged(&limit, spawned.exit(), spent)))
            }
        }
    }
}

impl State for Marking {
    type Next = Ended<Result<Answer, Failure>>;

    fn next(self, read: <Self::Asks as Request>::Answer) -> Ended<Result<Answer, Failure>> {
        let Marking { mark, timed, limit, spawned } = self;
        let spent = match read {
            Ok(seconds) => Wall::from_seconds(*seconds.inner())
                .and_then(|start| spawned.spent(Some(start)))
                .ok_or(Failure::Unmarked(mark)),
            Err(Unparsed::Refused { file, said }) => Err(Failure::Unreadable { path: file, said }),
            Err(Unparsed::Unread { .. }) => Err(Failure::Unmarked(mark)),
        };
        Ended::new(spent.and_then(|took| timed.judged(&limit, spawned.exit(), took)))
    }
}

impl Unfinished<'_> {
    pub(crate) fn new(stage: &StageName) -> Unfinished<'_> {
        Unfinished(stage)
    }

    pub(crate) fn annotation(&self) -> Annotation {
        Annotation::new(Level::Error, Message::new(format!("{} failed", self.0)))
    }
}
