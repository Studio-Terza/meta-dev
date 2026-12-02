use console_ports::Console;
use dispatch_ports::Shell;
use invariants::Ignoring;
use machine::{Answered, Asked};
use pipeline::Measure;
use timer_ports::{Clock, Elapsed, Wall};

use crate::cli::request::ignored::Ignored;

#[derive(Debug)]
pub struct Crew<'ports, C: Clock, G: Shell, T: Console> {
    clock: &'ports C,
    shell: &'ports G,
    console: &'ports T,
}

impl<'ports, C: Clock, G: Shell, T: Console> Crew<'ports, C, G, T> {
    pub fn new(clock: &'ports C, shell: &'ports G, console: &'ports T) -> Crew<'ports, C, G, T> {
        Crew { clock, shell, console }
    }

    pub fn now(&self) -> Wall {
        self.clock.now()
    }

    pub fn performed(&self, start: Wall, heard: &[Answered], asked: &Asked) -> Answered {
        let before = start.after(Elapsed::total(heard.iter().map(Answered::took)));
        let (after, ran) = match asked {
            Asked::Ran(calls) => (
                self.clock.now(),
                self.shell.fanned(calls).into_iter().map(|ran| ran.ignoring(Ignored::Unrun)).collect(),
            ),
            Asked::Paused(pause) => (self.clock.paused(*pause), Vec::new()),
            Asked::Said(line) => {
                let _said = self.console.said(line).ignoring(Ignored::Unsaid);
                (self.clock.now(), Vec::new())
            }
        };
        Answered::new(after.since(before), ran)
    }
}
