use std::path::PathBuf;
use std::process::ExitCode;

use console_ports::{Answer, Argument};
use dispatch_ports::{Call, DispatchFailure, Ran, Shell};
use file_ports::Files;
use github_ports::{Annotation, Level, Message};
use grammar::lines::Lines;
use newtype::Wrapping;
use pipeline::Verdict;
use timer_ports::{Clock, Deadline, Timeout, Wall};

use crate::failure::Failure;
use crate::limits::{Stage, Took};
use crate::named::{File, Program, StageName, Word};
use crate::ports::Ports;

#[derive(Debug)]
pub struct Timed {
    limits: File,
    stage: StageName,
    since: Option<File>,
    program: Program,
    arguments: Vec<Word>,
}

#[derive(Debug)]
struct Judged<'timed> {
    stage: &'timed StageName,
    limit: &'timed Stage,
    verdict: Verdict,
    spent: Took,
}

#[derive(Debug)]
struct Unfinished<'timed>(&'timed StageName);

impl Timed {
    const CURRENT: &'static str = ".";

    pub(crate) fn new(
        [limits, stage]: [&Argument; 2],
        since: Option<&Argument>,
        program: &Argument,
        arguments: &[Argument],
    ) -> Timed {
        Timed {
            limits: File::new(limits.path()),
            stage: StageName::new(stage.lossy()),
            since: since.map(|mark| File::new(mark.path())),
            program: Program::new(program.lossy()),
            arguments: arguments.iter().map(|argument| Word::new(argument.lossy())).collect(),
        }
    }

    pub(crate) fn answered(&self, ports: &Ports<'_, impl Files, impl Clock, impl Shell>) -> Result<Answer, Failure> {
        let limit = Stage::read(ports, &self.limits, &self.stage)?;
        let begun = ports.clock().now();
        let deadline = Deadline::after(begun, Timeout::new(u32::MAX));
        let spoken = self.arguments.iter().map(|argument| argument.inner().clone()).collect();
        let call = Call::new(self.program.inner().clone(), spoken, PathBuf::from(Timed::CURRENT), deadline);
        let ran = ports.shell().ran(&call.inherited()).map_err(|failure| self.unstarted(failure))?;
        let ended = ports.clock().now();
        let start = self.since.as_ref().map_or(Ok(begun), |mark| Timed::marked(ports, mark, ended))?;
        let spent = Took::from(ended.since(start));
        let verdict = limit.judged(spent)?;
        let unfinished = match ran {
            Ran::Succeeded(_) => None,
            Ran::Failed(..) | Ran::Overdue => Some(Unfinished(&self.stage)),
        };
        let code = match (&unfinished, verdict) {
            (None, Verdict::Within | Verdict::Warned) => ExitCode::SUCCESS,
            (Some(_), _) | (None, Verdict::Over) => ExitCode::FAILURE,
        };
        let judged = Judged { stage: &self.stage, limit: &limit, verdict, spent };
        let opened = Answer::new(code);
        let told = match unfinished {
            Some(failed) => opened.showing(failed.annotation()),
            None => opened,
        };
        Ok(told.showing(judged.annotation()))
    }

    fn marked(ports: &Ports<'_, impl Files, impl Clock, impl Shell>, mark: &File, now: Wall) -> Result<Wall, Failure> {
        let text = ports.read(mark)?;
        let first = Lines::from(text.read()).into_iter().next().unwrap_or_default();
        let unmarked = || Failure::Unmarked(mark.clone());
        let seconds = first.parse::<f64>().map_err(|_unparsed| unmarked())?;
        Wall::from_seconds(seconds).filter(|start| *start <= now).ok_or_else(unmarked)
    }

    fn unstarted(&self, failure: DispatchFailure) -> Failure {
        match failure {
            DispatchFailure::Spawn(source) => Failure::Unstarted { program: self.program.clone(), source },
            DispatchFailure::Collect(_) | DispatchFailure::Unjoined | DispatchFailure::Kill(_) => {
                Failure::Dispatched(failure)
            }
        }
    }
}

impl Unfinished<'_> {
    fn annotation(&self) -> Annotation {
        Annotation::new(Level::Error, Message::new(format!("{} failed", self.0)))
    }
}

impl Judged<'_> {
    fn annotation(&self) -> Annotation {
        let Judged { stage, limit, verdict, spent } = self;
        let (warn, block) = (limit.warn, limit.block);
        match verdict {
            Verdict::Within => Annotation::new(
                Level::Notice,
                Message::new(format!("{stage}: within warn {warn} s and block {block} s, took {spent}")),
            ),
            Verdict::Warned => Annotation::new(
                Level::Warning,
                Message::new(format!("{stage}: above warn {warn} s, within block {block} s, took {spent}")),
            ),
            Verdict::Over => {
                Annotation::new(Level::Error, Message::new(format!("{stage}: above block {block} s, took {spent}")))
            }
        }
    }
}
