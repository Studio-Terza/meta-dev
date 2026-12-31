mod count;
mod failure;
pub(crate) mod outcome;
mod request;
pub(crate) mod uttered;

use std::fmt::Debug;

use console_ports::{Argument, Environment, Heard};
use design_messages::StreamSchema;
use dispatch_ports::{Call, Fan};
use file_ports::Files;
use machine::{Answerer, Commit, Crew, Statement, Tape};
use port_core::{Real, Run, Serve};
use store_ports::{Opens, Read, Write};
use timer_ports::{Now, Wall};

pub use count::{Axis, Permille};
pub use failure::Failure;
use request::{Ground, Kept, Request};
use uttered::{Settled, Uttered};

#[derive(Debug)]
pub struct Agents<C, G, F, O> {
    clock: C,
    shell: G,
    files: F,
    opener: O,
}

#[derive(Debug)]
pub struct Cli<'environment, E: Environment> {
    environment: &'environment E,
}

#[derive(Debug)]
struct Invoked {
    request: Request,
    ground: Ground,
    heard: Option<Heard>,
}

impl<C, G, F, O> Agents<C, G, F, O>
where
    C: Serve<Now> + Real,
    G: Serve<Call> + Serve<Fan> + Real,
    F: Files + Real,
    O: Opens<Store: Serve<Read<Statement>> + Serve<Write<Commit>>> + Real,
{
    pub fn new(clock: C, shell: G, files: F, opener: O) -> Agents<C, G, F, O> {
        Agents { clock, shell, files, opener }
    }
}

impl<'environment, E: Environment> Cli<'environment, E> {
    pub fn new(environment: &'environment E) -> Cli<'environment, E> {
        Cli { environment }
    }

    pub fn rooted<C, G, F, O>(
        &self,
        agents: Agents<C, G, F, O>,
        arguments: impl Iterator<Item = Argument>,
    ) -> Uttered<Settled>
    where
        C: Serve<Now> + Real + Debug,
        G: Serve<Call> + Serve<Fan> + Real + Debug,
        F: Files + Real + Debug,
        O: Opens<Store: Serve<Read<Statement>> + Serve<Write<Commit>> + Debug> + Real,
    {
        let run = Run::root();
        let clock = run.port(agents.clock);
        let shell = run.port(agents.shell);
        let played = self.invoked(arguments).and_then(|invoked| {
            let opened = agents.opener.file::<StreamSchema>(invoked.ground.kept(Kept::Store));
            let store = run.port(opened);
            let crew = Crew::new(&clock, &shell, &agents.files, &store);
            crew.played(|tape| invoked.played(tape))
        });
        Invoked::uttered(played).settled(run.finish())
    }

    pub fn recorded(
        &self,
        arguments: impl Iterator<Item = Argument>,
        start: Wall,
        answers: &impl Answerer,
    ) -> Uttered<Settled> {
        let run = Run::root();
        let played = self.invoked(arguments).and_then(|invoked| invoked.played(Tape::new(start, answers)));
        Invoked::uttered(played).settled(run.finish())
    }

    fn invoked(&self, arguments: impl Iterator<Item = Argument>) -> Result<Invoked, Failure> {
        let request = Request::parsed(arguments)?;
        let ground = request.ground(self.environment.variables())?;
        let heard = request.heard(self.environment)?;
        Ok(Invoked { request, ground, heard })
    }
}

impl Invoked {
    fn played<A: Answerer>(&self, tape: Tape<'_, A>) -> Result<Uttered, Failure> {
        let Invoked { request, ground, heard } = self;
        request.written(heard.as_ref(), ground, tape)
    }

    fn uttered(played: Result<Uttered, Failure>) -> Uttered {
        match played {
            Ok(uttered) => uttered,
            Err(failure) => Uttered::silent(Err(failure)),
        }
    }
}
