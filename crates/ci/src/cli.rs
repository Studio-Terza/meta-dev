use std::fmt::Debug;

use console_ports::{Answer, Argument};
use dispatch_ports::{Call, Fan};
use file_ports::Files;
use machine::{Answerer, Crew, Driven, Ended, Played, Step, Tape, Unstored};
use port_core::{Run, Serve};
use timer_ports::{Now, Wall};

use crate::failure::Failure;
use crate::kills::Kills;

#[derive(Debug)]
pub struct Cli(Step<Kills, Result<Answer, Failure>>);

impl Cli {
    #[must_use]
    pub fn from_args(arguments: &[Argument]) -> Cli {
        Cli(match Kills::try_from(arguments) {
            Ok(kills) => Step::Next(kills),
            Err(failure) => Step::Ended(Ended::new(Err(failure))),
        })
    }

    pub fn answer(
        self,
        files: &(impl Files + Debug),
        clock: impl Serve<Now> + Debug,
        shell: impl Serve<Call> + Serve<Fan> + Debug,
    ) -> Answer {
        let run = Run::root();
        let wall = run.port(clock);
        let programs = run.port(shell);
        let unstored = run.port(Unstored);
        let crew = Crew::new(&wall, &programs, files, &unstored);
        Cli::answered(crew.played(|tape| self.0.driven(tape)))
    }

    #[must_use]
    pub fn recorded(self, start: Wall, answers: &impl Answerer) -> Answer {
        Cli::answered(self.0.driven(Tape::new(start, answers)))
    }

    fn answered(played: Played<Result<Answer, Failure>>) -> Answer {
        Answer::answered(match played {
            Played::Out(ended) => ended,
            Played::Short(exhausted) => Err(Failure::from(exhausted)),
        })
    }
}
