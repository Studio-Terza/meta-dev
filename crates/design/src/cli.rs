mod built;
mod count;
mod failure;
pub(crate) mod outcome;
mod request;
pub(crate) mod uttered;

use console_ports::{Argument, ConsoleFiller, Environment, Heard, Variables};
use design_messages::StreamSchema;
use dispatch_ports::ShellFiller;
use file_ports::Files;
use machine::{Answered, Answerer, Crew, Played, Tape};
use newtype::Wrapping;
use port_core::{Real, Run};
use store_ports::Opens;
use timer_ports::{ClockFiller, Wall};

pub use built::Built;
pub use count::Count;
pub use failure::Failure;
use request::{Ground, Kept, Located, Request};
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
    located: Located,
    heard: Option<Heard>,
    variables: Variables,
    built: Built,
}

impl<C: ClockFiller + Real, G: ShellFiller + Real, T: ConsoleFiller + Real, F: Files + Real, O: Opens + Real>
    Agents<C, G, T, F, O>
{
    pub fn new(clock: C, shell: G, console: T, files: F, opener: O) -> Agents<C, G, T, F, O> {
        Agents { clock, shell, console, files, opener }
    }
}

impl<'environment, E: Environment> Cli<'environment, E> {
    pub fn new(environment: &'environment E, built: Built) -> Cli<'environment, E> {
        Cli { environment, built }
    }

    pub fn rooted<
        C: ClockFiller + Real,
        G: ShellFiller + Real,
        T: ConsoleFiller + Real,
        F: Files + Real,
        O: Opens + Real,
    >(
        &self,
        agents: Agents<C, G, T, F, O>,
        arguments: impl Iterator<Item = Argument>,
    ) -> Uttered<Settled> {
        let run = Run::root();
        let clock = run.port(agents.clock);
        let shell = run.port(agents.shell);
        let console = run.port(agents.console);
        let uttered = match self.invoked(arguments) {
            Ok(invoked) => {
                let opened = agents.opener.file::<StreamSchema>(invoked.located.kept(Kept::Store).into_inner());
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
        let uttered = match self.invoked(arguments) {
            Ok(invoked) => Invoked::uttered(invoked.played(Tape::new(start, answers))),
            Err(failure) => Uttered::silent(Err(failure)),
        };
        uttered.settled(run.finish())
    }

    fn invoked(&self, arguments: impl Iterator<Item = Argument>) -> Result<Invoked, Failure> {
        let request = Request::parsed(arguments)?;
        let variables = self.environment.variables();
        let located = request.located(&variables)?;
        let heard = request.command().heard(self.environment)?;
        Ok(Invoked { request, located, heard, variables, built: self.built })
    }
}

impl Invoked {
    fn played<A: Answerer>(&self, tape: Tape<A>) -> Played<Result<Uttered, Failure>> {
        let Invoked { request, located, heard, variables, built } = self;
        let ground = Ground::new(located.clone(), variables);
        request.command().written(heard.as_ref(), &ground, *built, tape)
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
