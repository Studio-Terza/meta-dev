mod count;
mod failure;
pub(crate) mod outcome;
mod request;
pub(crate) mod uttered;

use std::ffi::OsString;

use console_ports::{ConsoleFiller, Environment, Heard, Variables};
use dispatch_ports::ShellFiller;
use file_ports::Disk;
use port_core::{Real, Run};
use sqlite_ports::SqliteOpener;
use store_ports::{StorePort, StoreUnreleased};
use timer_ports::{ClockFiller, Wall};

pub use count::Count;
pub use failure::Failure;
pub use request::{Answer, Asked};
use request::{Crew, Ground, Kept, Located, Request, Tape};
use uttered::{Settled, Uttered};

#[derive(Debug)]
pub struct Agents<C, G, T> {
    clock: C,
    shell: G,
    console: T,
}

#[derive(Debug)]
pub struct Cli<'environment, E: Environment> {
    environment: &'environment E,
}

#[derive(Debug)]
struct Invoked {
    request: Request,
    located: Located,
    heard: Option<Heard>,
    variables: Variables,
}

impl<C: ClockFiller + Real, G: ShellFiller + Real, T: ConsoleFiller + Real> Agents<C, G, T> {
    pub fn new(clock: C, shell: G, console: T) -> Agents<C, G, T> {
        Agents { clock, shell, console }
    }
}

impl<'environment, E: Environment> Cli<'environment, E> {
    pub fn new(environment: &'environment E) -> Cli<'environment, E> {
        Cli { environment }
    }

    pub fn rooted<C: ClockFiller + Real, G: ShellFiller + Real, T: ConsoleFiller + Real>(
        &self,
        agents: Agents<C, G, T>,
        arguments: impl Iterator<Item = OsString>,
    ) -> Uttered<Settled> {
        let run = Run::root();
        let clock = run.port(agents.clock);
        let shell = run.port(agents.shell);
        let console = run.port(agents.console);
        let crew = Crew::new(&clock, &shell, &console);
        let uttered = match self.invoked(arguments) {
            Ok(invoked) => invoked.replayed(&run, &crew, crew.now(), Vec::new()),
            Err(failure) => Uttered::silent(Err(failure)),
        };
        uttered.settled(run.finish())
    }

    pub fn recorded(
        &self,
        arguments: impl Iterator<Item = OsString>,
        start: Wall,
        answers: &[Answer],
    ) -> Uttered<Settled> {
        let run = Run::root();
        let uttered = match self.invoked(arguments) {
            Ok(invoked) => invoked.passed(&run, start, answers),
            Err(failure) => Uttered::silent(Err(failure)),
        };
        uttered.settled(run.finish())
    }

    fn invoked(&self, arguments: impl Iterator<Item = OsString>) -> Result<Invoked, Failure> {
        let request = Request::parsed(arguments)?;
        let variables = self.environment.variables();
        let located = request.located(&variables)?;
        let heard = request.command().heard(self.environment)?;
        Ok(Invoked { request, located, heard, variables })
    }
}

impl Invoked {
    fn replayed<C: ClockFiller, G: ShellFiller, T: ConsoleFiller>(
        &self,
        run: &Run,
        crew: &Crew<'_, port_core::Port<'_, C>, port_core::Port<'_, G>, port_core::Port<'_, T>>,
        start: Wall,
        answers: Vec<Answer>,
    ) -> Uttered {
        let uttered = self.passed(run, start, &answers);
        match AsRef::<[Asked]>::as_ref(&uttered).get(answers.len()) {
            Some(next) => {
                let answer = crew.performed(start, &answers, next);
                self.replayed(run, crew, start, [answers, vec![answer]].concat())
            }
            None => uttered,
        }
    }

    fn passed(&self, run: &Run, start: Wall, answers: &[Answer]) -> Uttered {
        let Invoked { request, located, heard, variables } = self;
        let tape = Tape::new(start, located.kept(Kept::Agents), answers);
        let store = StorePort::new(run.port(request.opened(located, &SqliteOpener)));
        let ground = Ground::new(run, Disk, located.clone(), &store, variables);
        let uttered = match request.command().written(heard.as_ref(), &ground, &tape) {
            Ok(uttered) => uttered,
            Err(failure) => Uttered::silent(Err(failure)),
        };
        drop(ground);
        let StoreUnreleased { lock } = store.unreleased();
        uttered.asking(tape.asked()).released(lock)
    }
}
