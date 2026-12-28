use std::process::ExitCode;

use console_ports::{Answer, Argument};
use dispatch_ports::Ran;
use file_ports::Location;
use github_ports::{Annotation, Level, Message};
use grammar::lines::Lines;
use machine::{Boxed, Ended, Read, Request, Spawn, Spawned, State, Step};
use machine_derive::{Asking, Next};
use newtype::Wrapping;
use pipeline::Verdict;
use timer_ports::Wall;

use crate::failure::Failure;
use crate::limits::{Stage, Took};
use crate::named::{File, Program, StageName, Word};

#[derive(Asking, Debug)]
pub(crate) struct Timed {
    #[asks]
    read: Read,
    limits: File,
    stage: StageName,
    since: Option<File>,
    program: Program,
    arguments: Vec<Word>,
}

#[derive(Debug)]
pub(crate) struct Judged<'timed> {
    stage: &'timed StageName,
    limit: &'timed Stage,
    verdict: Verdict,
    spent: Took,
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
    mark: Read,
    file: File,
    timed: Timed,
    limit: Stage,
    ran: Ran,
    ended: Wall,
}

impl Timed {
    const CURRENT: &'static str = ".";

    pub(crate) fn new(
        [limits, stage]: [&Argument; 2],
        since: Option<&Argument>,
        program: &Argument,
        arguments: &[Argument],
    ) -> Timed {
        let said = |argument: &Argument| argument.as_os_str().to_string_lossy().into_owned();
        let file = File::from(limits);
        Timed {
            read: Read(file.asked()),
            limits: file,
            stage: StageName::new(said(stage)),
            since: since.map(File::from),
            program: Program::new(said(program)),
            arguments: arguments.iter().map(|argument| Word::new(said(argument))).collect(),
        }
    }

    fn judged(&self, limit: &Stage, ran: &Ran, spent: Took) -> Result<Answer, Failure> {
        let verdict = limit.judged(spent)?;
        let unfinished = match ran {
            Ran::Succeeded(_) => None,
            Ran::Failed(..) | Ran::Overdue => Some(Unfinished(&self.stage)),
        };
        let code = match (&unfinished, verdict) {
            (None, Verdict::Within | Verdict::Warned) => ExitCode::SUCCESS,
            (Some(_), _) | (None, Verdict::Over) => ExitCode::FAILURE,
        };
        let judged = Judged { stage: &self.stage, limit, verdict, spent };
        let opened = Answer::new(code);
        let told = match unfinished {
            Some(failed) => opened.showing(failed.annotation()),
            None => opened,
        };
        Ok(told.showing(judged.annotation()))
    }
}

impl State for Timed {
    type Next = Step<Spawning, Result<Answer, Failure>>;

    fn next(self, read: <Self::Asks as Request>::Answer) -> Step<Spawning, Result<Answer, Failure>> {
        let limited = read
            .map_err(|said| Failure::Unreadable { path: self.limits.clone(), said })
            .and_then(|text| Stage::read(&text, &self.stage));
        match limited {
            Ok(limit) => {
                let spawn = Spawn {
                    program: machine::Program::new(self.program.inner().clone()),
                    arguments: self
                        .arguments
                        .iter()
                        .map(|argument| machine::Word::new(argument.inner().clone()))
                        .collect(),
                    directory: machine::File::new(Location::from(Timed::CURRENT)),
                };
                Step::Next(Spawning { spawn, timed: self, limit })
            }
            Err(failure) => Step::Ended(Ended(Err(failure))),
        }
    }
}

impl State for Spawning {
    type Next = Finished;

    fn next(self, Spawned { ran: finished, took, ended }: <Self::Asks as Request>::Answer) -> Finished {
        let Spawning { timed, limit, .. } = self;
        match (finished, timed.since.clone()) {
            (Err(said), _) => Finished::Ended(Ended(Err(Failure::Unstarted { program: timed.program, said }))),
            (Ok(ran), Some(mark)) => {
                let marking = Marking { mark: Read(mark.asked()), file: mark, timed, limit, ran, ended };
                Finished::Marking(Boxed::new(marking))
            }
            (Ok(ran), None) => Finished::Ended(Ended(timed.judged(&limit, &ran, Took::from(took)))),
        }
    }
}

impl State for Marking {
    type Next = Ended<Result<Answer, Failure>>;

    fn next(self, read: <Self::Asks as Request>::Answer) -> Ended<Result<Answer, Failure>> {
        let Marking { file, timed, limit, ran, ended, .. } = self;
        let unmarked = || Failure::Unmarked(file.clone());
        let started = read.map_err(|said| Failure::Unreadable { path: file.clone(), said }).and_then(|text| {
            let first = Lines::from(text.read()).into_iter().next().unwrap_or_default();
            let seconds = first.parse::<f64>().map_err(|_unparsed| unmarked())?;
            Wall::from_seconds(seconds).filter(|start| *start <= ended).ok_or_else(unmarked)
        });
        Ended(started.and_then(|start| timed.judged(&limit, &ran, Took::from(ended.since(start)))))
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

impl Judged<'_> {
    pub(crate) fn new<'timed>(
        stage: &'timed StageName,
        limit: &'timed Stage,
        verdict: Verdict,
        spent: Took,
    ) -> Judged<'timed> {
        Judged { stage, limit, verdict, spent }
    }

    pub(crate) fn annotation(&self) -> Annotation {
        let Judged { stage, limit, verdict, spent } = self;
        let (warn, took) = (limit.warn, spent.seconds());
        let block = limit.block.map_or_else(|| String::from("none, so it reports only"), |block| format!("{block} s"));
        match verdict {
            Verdict::Within => Annotation::new(
                Level::Notice,
                Message::new(format!("{stage}: within warn {warn} s and block {block}, took {took} s")),
            ),
            Verdict::Warned => Annotation::new(
                Level::Warning,
                Message::new(format!("{stage}: above warn {warn} s, within block {block}, took {took} s")),
            ),
            Verdict::Over => {
                Annotation::new(Level::Error, Message::new(format!("{stage}: above block {block}, took {took} s")))
            }
        }
    }
}
