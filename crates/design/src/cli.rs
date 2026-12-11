mod built;
mod count;
mod failure;
pub(crate) mod outcome;
mod request;
pub(crate) mod uttered;

use console_ports::{Argument, Environment, Heard, Shown};
use design_messages::StreamSchema;
use dispatch_ports::{Call, Fan};
use file_ports::Files;
use machine::{Answered, Answerer, Commit, Crew, Played, Statement, Tape};
use port_core::{Real, Run, Serve};
use store_ports::{Opens, Read, Write};
use timer_ports::{Now, Pause, Wall};

pub use built::Built;
pub use count::{Axis, Count, Missed, Permille, Sought};
pub use failure::Failure;
use request::{Ground, Kept, Request};
use uttered::{Settled, Uttered};

#[derive(Debug)]
pub struct Agents<C, G, T, F, O> {
    clock: C,
    shell: G,
    console: T,
    files: F,
    opener: O,
}

#[derive(Debug)]
pub struct Cli<'environment, E: Environment> {
    environment: &'environment E,
    built: Built,
}

#[derive(Debug)]
struct Invoked {
    request: Request,
    ground: Ground,
    heard: Option<Heard>,
    built: Built,
}

impl<C, G, T, F, O> Agents<C, G, T, F, O>
where
    C: Serve<Now> + Serve<Pause> + Real,
    G: Serve<Call> + Serve<Fan> + Real,
    T: Serve<Shown> + Real,
    F: Files + Real,
    O: Opens<Store: Serve<Read<Statement>> + Serve<Write<Commit>>> + Real,
{
    pub fn new(clock: C, shell: G, console: T, files: F, opener: O) -> Agents<C, G, T, F, O> {
        Agents { clock, shell, console, files, opener }
    }
}

impl<'environment, E: Environment> Cli<'environment, E> {
    pub fn new(environment: &'environment E, built: Built) -> Cli<'environment, E> {
        Cli { environment, built }
    }

    pub fn rooted<C, G, T, F, O>(
        &self,
        agents: Agents<C, G, T, F, O>,
        arguments: impl Iterator<Item = Argument>,
    ) -> Uttered<Settled>
    where
        C: Serve<Now> + Serve<Pause> + Real,
        G: Serve<Call> + Serve<Fan> + Real,
        T: Serve<Shown> + Real,
        F: Files + Real,
        O: Opens<Store: Serve<Read<Statement>> + Serve<Write<Commit>>> + Real,
    {
        let run = Run::root();
        let clock = run.port(agents.clock);
        let shell = run.port(agents.shell);
        let console = run.port(agents.console);
        let uttered = match self.invoked(arguments, clock.ask(Now)) {
            Ok(invoked) => {
                let kept = invoked.ground.kept(Kept::Store);
                let opened = kept.at(|at| agents.opener.file::<StreamSchema>(at));
                let store = run.port(opened);
                let crew = Crew::new(&clock, &shell, &console, &agents.files).stored(&store);
                Invoked::uttered(crew.played(|tape| invoked.played(tape)))
            }
            Err(failure) => Uttered::silent(Err(failure)),
        };
        uttered.settled(run.finish())
    }

    pub fn recorded(
        &self,
        arguments: impl Iterator<Item = Argument>,
        start: Wall,
        answers: &[Answered],
    ) -> Uttered<Settled> {
        let run = Run::root();
        let uttered = match self.invoked(arguments, start) {
            Ok(invoked) => Invoked::uttered(invoked.played(Tape::new(start, answers))),
            Err(failure) => Uttered::silent(Err(failure)),
        };
        uttered.settled(run.finish())
    }

    fn invoked(&self, arguments: impl Iterator<Item = Argument>, now: Wall) -> Result<Invoked, Failure> {
        let request = Request::parsed(arguments)?;
        let ground = request.ground(self.environment.variables(), now)?;
        let heard = request.made(|command| command.clone().heard(self.environment))?;
        Ok(Invoked { request, ground, heard, built: self.built })
    }
}

impl Invoked {
    fn played<A: Answerer>(&self, tape: Tape<A>) -> Played<Result<Uttered, Failure>> {
        let Invoked { request, ground, heard, built } = self;
        request.made(|command| command.clone().written(heard.as_ref(), ground, *built, tape))
    }

    fn uttered(played: Played<Result<Uttered, Failure>>) -> Uttered {
        let Played { asked, ended } = played;
        let uttered = match ended {
            Some(Ok(uttered)) => uttered,
            Some(Err(failure)) => Uttered::silent(Err(failure)),
            None => Uttered::silent(Err(Failure::Unanswered)),
        };
        uttered.asking(asked)
    }
}
