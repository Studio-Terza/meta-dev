use console_ports::{Answer, Argument, Exit};
use dispatch_ports::Ran;
use file_ports::{Location, Text};
use github_ports::{Annotation, Level, Message};
use grammar::lines::Lines;
use machine::{Answerer, Driven, Ended, Played, Program, Read, Refusal, Spawn, Spawned, Step, Tape, Word};
use machine_derive::{Driven, State};
use pipeline::Verdict;
use timer_ports::{Elapsed, Wall};

use crate::failure::Failure;
use crate::limits::Stage;
use crate::named::{File, StageName};

#[derive(Clone, Debug)]
pub struct Timed {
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
    spent: Elapsed,
}

#[derive(Debug)]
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
            stage: StageName::new(Text::new(stage.lossy())),
            since: since.map(|mark| File::new(mark.path())),
            program: Program::new(program.lossy()),
            arguments: arguments.iter().map(|argument| Word::new(argument.lossy())).collect(),
        }
    }

    pub(crate) fn played<A: Answerer>(self, tape: Tape<A>) -> Played<Result<Answer, Failure>> {
        Limiting { limits: Read(self.limits.asked()), timed: self }.driven(tape)
    }

    fn judged(&self, limit: &Stage, ran: &Ran, spent: Elapsed) -> Answer {
        let verdict = limit.judged(spent);
        let unfinished = match ran {
            Ran::Succeeded(_) => None,
            Ran::Failed(..) | Ran::Overdue => Some(Unfinished(&self.stage)),
        };
        let code = match (&unfinished, verdict) {
            (None, Verdict::Within | Verdict::Warned) => Exit::Clean,
            (Some(_), _) | (None, Verdict::Over) => Exit::Failed,
        };
        let judged = Judged { stage: &self.stage, limit, verdict, spent };
        let opened = Answer::from(code);
        let told = match unfinished {
            Some(failed) => opened.showing(failed.annotation()),
            None => opened,
        };
        told.showing(judged.annotation())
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
                    directory: File::new(Location::from(Timed::CURRENT)).asked(),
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
            let first = Lines::from(text.read()).into_iter().next().unwrap_or_default();
            let marked = first.parse::<Elapsed>().map_err(|_unspanned| unmarked())?;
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
        Annotation::new(Level::Error, Message::new(format!("{} failed", self.0)))
    }
}

impl Judged<'_> {
    pub(crate) fn new<'timed>(
        stage: &'timed StageName,
        limit: &'timed Stage,
        verdict: Verdict,
        spent: Elapsed,
    ) -> Judged<'timed> {
        Judged { stage, limit, verdict, spent }
    }

    pub(crate) fn annotation(&self) -> Annotation {
        let Judged { stage, limit, verdict, spent } = self;
        let (warn, took) = (limit.warn, spent);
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
