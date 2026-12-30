use console_ports::{Answer, Argument, Code};
use dispatch_ports::{Call, Output};
use file_ports::Location;
use github_ports::{Annotation, Level, Message};
use logos::Logos;
use machine::{Boxed, Ended, Exit, FileOf, Spawned, State, Step, Unparsed};
use machine_derive::{Asking, Next};
use newtype::Newtype;
use pipeline::Measure;
use timer_ports::{Elapsed, ExactSeconds, Timeout};

use crate::failure::Failure;
use crate::limits::{Judged, Limits};
use crate::named::StageName;

#[derive(Asking, Debug)]
pub(crate) struct Timed {
    #[asks]
    limits: FileOf<Limits>,
    stage: StageName,
    since: Option<FileOf<ExactSeconds>>,
    program: Argument,
    arguments: Vec<Argument>,
}

#[derive(Logos, json_derive::Foreign, Clone, Copy, Debug, PartialEq, Eq)]
enum Flag {
    #[token("--since")]
    Since,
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
    spawn: Call,
    timed: Timed,
    limits: Limits,
}

#[derive(Asking, Debug)]
pub(crate) struct Marking {
    #[asks]
    mark: FileOf<ExactSeconds>,
    timed: Timed,
    limits: Limits,
    spawned: Spawned,
}

impl TryFrom<&[Argument]> for Timed {
    type Error = Failure;

    fn try_from(given: &[Argument]) -> Result<Timed, Failure> {
        let [limits, stage, rest @ ..] = given else { return Err(Failure::Usage) };
        let (since, run) = match rest {
            [flag, mark, run @ ..] if !run.is_empty() && flag.word() == Some(Flag::Since) => (Some(mark.into()), run),
            run => (None, run),
        };
        let (program, arguments) = run.split_first().ok_or(Failure::Usage)?;
        Ok(Timed {
            limits: limits.into(),
            stage: stage.into(),
            since,
            program: program.clone(),
            arguments: arguments.to_vec(),
        })
    }
}

impl Timed {
    const CURRENT: &'static str = ".";

    fn spawn(&self) -> Call {
        let arguments = self.arguments.iter().map(Argument::to_string).collect();
        let here = Location::from(Timed::CURRENT);
        Call::new(self.program.to_string(), arguments, here, Timeout::LONGEST).printing(Output::Inherited)
    }

    fn judged(&self, limits: &Limits, exit: Exit, spent: Elapsed) -> Result<Answer, Failure> {
        let judged = limits.judged(&self.stage, &self.stage, spent)?;
        let unfinished = match exit {
            Exit::Passed => None,
            Exit::Failed => Some(Unfinished(&self.stage)),
        };
        let code = match (&unfinished, &judged) {
            (None, Judged::Fitting(_)) => Code::Passed,
            (Some(_), _) | (None, Judged::Over(_)) => Code::Failed,
        };
        let opened = Answer::new(code);
        let told = match unfinished {
            Some(failed) => opened.showing(failed.annotation()),
            None => opened,
        };
        Ok(match judged {
            Judged::Fitting(annotation) | Judged::Over(annotation) => told.showing(annotation),
        })
    }
}

impl State for Timed {
    type Next = Step<Spawning, Result<Answer, Failure>>;

    fn next(self, read: Self::Answer) -> Step<Spawning, Result<Answer, Failure>> {
        match read.map_err(Failure::from).and_then(|limits| limits.staged(&self.stage)) {
            Ok(limits) => Step::Next(Spawning { spawn: self.spawn(), timed: self, limits }),
            Err(failure) => Step::Ended(Ended::new(Err(failure))),
        }
    }
}

impl State for Spawning {
    type Next = Finished;

    fn next(self, ran: Self::Answer) -> Finished {
        let Spawning { spawn, timed, limits } = self;
        match (ran, timed.since.clone()) {
            (Err(said), _) => Finished::Ended(Ended::new(Err(Failure::Unstarted(Box::new(spawn), said)))),
            (Ok(spawned), Some(mark)) => Finished::Marking(Boxed::new(Marking { mark, timed, limits, spawned })),
            (Ok(spawned), None) => {
                let spent = Elapsed::total(spawned.spent(None));
                Finished::Ended(Ended::new(timed.judged(&limits, spawned.exit(), spent)))
            }
        }
    }
}

impl State for Marking {
    type Next = Ended<Result<Answer, Failure>>;

    fn next(self, read: Self::Answer) -> Ended<Result<Answer, Failure>> {
        let Marking { mark, timed, limits, spawned } = self;
        let spent = match read {
            Ok(seconds) => seconds.began().and_then(|start| spawned.spent(Some(start))).ok_or(Failure::Unmarked(mark)),
            Err(Unparsed::Refused { file, said }) => Err(Failure::Unreadable { path: file, said }),
            Err(Unparsed::Unread { .. }) => Err(Failure::Unmarked(mark)),
        };
        Ended::new(spent.and_then(|took| timed.judged(&limits, spawned.exit(), took)))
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
