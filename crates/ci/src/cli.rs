use std::fmt::Debug;

use console_ports::{Answer, Argument, Shown};
use dispatch_ports::{Call, Fan};
use file_ports::Files;
use machine::{Answerer, Crew, Driven, Ended, Played, Tape, Unstored};
use machine_derive::Next;
use port_core::{Run, Serve};
use timer_ports::{Now, Pause, Wall};

use crate::budgets::Budgets;
use crate::cone::Cone;
use crate::failure::Failure;
use crate::kills::Kills;
use crate::mutants::Plan;
use crate::shard::Shard;
use crate::suites::Suites;
use crate::sweep::Sweep;
use crate::timed::Timed;

#[derive(Debug)]
pub struct Cli(Command);

#[derive(Next, Debug)]
enum Command {
    Timed(Timed),
    Plan(Plan),
    Sweep(Sweep),
    Shard(Shard),
    Kills(Kills),
    Cone(Cone),
    Budgets(Budgets),
    Suites(Suites),
    Usage(Ended<Result<Answer, Failure>>),
}

impl Command {
    const TIMED: &'static str = "timed";
    const PLAN: &'static str = "mutants-plan";
    const SWEEP: &'static str = "mutants-sweep";
    const SHARD: &'static str = "mutants-shard";
    const KILLS: &'static str = "kill-matrix";
    const CONE: &'static str = "cone";
    const BUDGETS: &'static str = "crate-budgets";
    const SUITES: &'static str = "crate-tests";
}

impl TryFrom<&[Argument]> for Command {
    type Error = Failure;

    fn try_from(arguments: &[Argument]) -> Result<Command, Failure> {
        let (named, given) = arguments.split_first().ok_or(Failure::Usage)?;
        match named.to_string().as_str() {
            Command::TIMED => Timed::try_from(given).map(Command::Timed),
            Command::PLAN => Plan::try_from(given).map(Command::Plan),
            Command::SWEEP => Sweep::try_from(given).map(Command::Sweep),
            Command::SHARD => Shard::try_from(given).map(Command::Shard),
            Command::KILLS => Kills::try_from(given).map(Command::Kills),
            Command::CONE => Cone::try_from(given).map(Command::Cone),
            Command::BUDGETS => Budgets::try_from(given).map(Command::Budgets),
            Command::SUITES => Suites::try_from(given).map(Command::Suites),
            _ => Err(Failure::Usage),
        }
    }
}

impl Cli {
    #[must_use]
    pub fn from_args(arguments: &[Argument]) -> Cli {
        Cli(match Command::try_from(arguments) {
            Ok(command) => command,
            Err(failure) => Command::Usage(Ended::new(Err(failure))),
        })
    }

    pub fn answer(
        self,
        files: &(impl Files + Debug),
        clock: impl Serve<Now> + Serve<Pause> + Debug,
        shell: impl Serve<Call> + Serve<Fan> + Debug,
        console: impl Serve<Shown> + Debug,
    ) -> Answer {
        let run = Run::root();
        let wall = run.port(clock);
        let programs = run.port(shell);
        let said = run.port(console);
        let unstored = run.port(Unstored);
        let crew = Crew::new(&wall, &programs, &said, files, &unstored);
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
