mod count;
mod failure;
pub(crate) mod outcome;
mod request;
pub(crate) mod uttered;

use std::ffi::OsString;

use console_ports::{ConsoleFiller, Environment, Heard, Variables};
use dispatch_ports::ShellFiller;
use file_ports::Files;
use port_core::{Real, Run};
use store_ports::Opens;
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
pub struct Cli<'environment, E: Environment, F: Files, O: Opens> {
    environment: &'environment E,
    keeping: Keeping<'environment, F, O>,
}

#[derive(Debug)]
struct Keeping<'environment, F: Files, O: Opens> {
    files: &'environment F,
    opens: &'environment O,
}

#[derive(Debug)]
struct Invoked<'environment, F: Files, O: Opens> {
    request: Request,
    located: Located,
    heard: Option<Heard>,
    variables: Variables,
    keeping: &'environment Keeping<'environment, F, O>,
}

impl<C: ClockFiller + Real, G: ShellFiller + Real, T: ConsoleFiller + Real> Agents<C, G, T> {
    pub fn new(clock: C, shell: G, console: T) -> Agents<C, G, T> {
        Agents { clock, shell, console }
    }
}

impl<'environment, E: Environment, F: Files, O: Opens> Cli<'environment, E, F, O> {
    pub fn new(
        environment: &'environment E,
        files: &'environment F,
        opens: &'environment O,
    ) -> Cli<'environment, E, F, O> {
        Cli { environment, keeping: Keeping { files, opens } }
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

    fn invoked(&self, arguments: impl Iterator<Item = OsString>) -> Result<Invoked<'_, F, O>, Failure> {
        let request = Request::parsed(arguments)?;
        let variables = self.environment.variables();
        let located = request.located(&variables)?;
        let heard = request.command().heard(self.environment)?;
        Ok(Invoked { request, located, heard, variables, keeping: &self.keeping })
    }
}

impl<F: Files, O: Opens> Invoked<'_, F, O> {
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
        let Invoked { request, located, heard, variables, keeping } = self;
        let tape = Tape::new(start, located.kept(Kept::Agents), answers);
        let store = run.port(request.opened(located, keeping.opens));
        let ground = Ground::new(run, keeping.files, located.clone(), &store, variables);
        let uttered = match request.command().written(heard.as_ref(), &ground, &tape) {
            Ok(uttered) => uttered,
            Err(failure) => Uttered::silent(Err(failure)),
        };
        uttered.asking(tape.asked())
    }
}
