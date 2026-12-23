use console_ports::{Answer, Argument, Shown};
use dispatch_ports::{Call, Fan};
use file_ports::Files;
use machine::{Answered, Answerer, Crew, Driven, Ended, Played, Tape, Unstored};
use port_core::Serve;
use timer_ports::{Now, Pause, Wall};

use crate::budgets::Budgets;
use crate::cone::Cone;
use crate::failure::Failure;
use crate::kills::Kills;
use crate::mutants::Plan;
use crate::named::Argued;
use crate::shard::Shard;
use crate::suites::Suites;
use crate::sweep::Sweep;
use crate::timed::Timed;
use crate::transform::Transform;

#[derive(Clone, Debug)]
pub enum Cli {
    Timed(Timed),
    Plan(Plan),
    Sweep(Sweep),
    Shard(Shard),
    Kills(Kills),
    Cone(Cone),
    Budgets(Budgets),
    Suites(Suites),
    Usage,
}

#[derive(strum::EnumString, Clone, Copy, Debug, PartialEq, Eq)]
enum Verb {
    #[strum(serialize = "timed")]
    Timed,
    #[strum(serialize = "mutants-plan")]
    Plan,
    #[strum(serialize = "mutants-sweep")]
    Sweep,
    #[strum(serialize = "mutants-shard")]
    Shard,
    #[strum(serialize = "kill-matrix")]
    Kills,
    #[strum(serialize = "cone")]
    Cone,
    #[strum(serialize = "crate-budgets")]
    Budgets,
    #[strum(serialize = "crate-tests")]
    Suites,
}

impl Argued for Cli {
    fn argued(arguments: &[Argument]) -> Option<Cli> {
        let (first, given) = arguments.split_first()?;
        match first.named()? {
            Verb::Timed => Timed::argued(given).map(Cli::Timed),
            Verb::Plan => Plan::argued(given).map(Cli::Plan),
            Verb::Sweep => Sweep::argued(given).map(Cli::Sweep),
            Verb::Shard => Shard::argued(given).map(Cli::Shard),
            Verb::Kills => Kills::argued(given).map(Cli::Kills),
            Verb::Cone => Cone::argued(given).map(Cli::Cone),
            Verb::Budgets => Budgets::argued(given).map(Cli::Budgets),
            Verb::Suites => Suites::argued(given).map(Cli::Suites),
        }
    }
}

impl Cli {
    #[must_use]
    pub fn from_args(arguments: &[Argument]) -> Cli {
        Cli::argued(arguments).unwrap_or(Cli::Usage)
    }

    pub fn answer(
        self,
        files: &impl Files,
        clock: &(impl Serve<Now> + Serve<Pause>),
        shell: &(impl Serve<Call> + Serve<Fan>),
        console: &impl Serve<Shown>,
    ) -> Answer {
        let crew = Crew::new(clock, shell, console, files, &Unstored);
        Cli::answered(crew.played(|tape| self.clone().played(tape)).ended)
    }

    #[must_use]
    pub fn recorded(self, start: Wall, answers: &[Answered]) -> Played<Answer> {
        let Played { asked, ended } = self.played(Tape::new(start, answers));
        Played { asked, ended: Some(Cli::answered(ended)) }
    }

    fn played<A: Answerer>(self, tape: Tape<A>) -> Played<Result<Answer, Failure>> {
        match self {
            Cli::Timed(timed) => timed.played(tape),
            Cli::Plan(plan) => plan.played(tape),
            Cli::Sweep(sweep) => sweep.played(tape),
            Cli::Shard(shard) => shard.played(tape),
            Cli::Kills(kills) => kills.played(tape),
            Cli::Cone(cone) => cone.played(tape),
            Cli::Budgets(budgets) => budgets.played(tape),
            Cli::Suites(suites) => suites.played(tape),
            Cli::Usage => Ended(Err(Failure::Usage)).driven(tape),
        }
    }

    fn answered(ended: Option<Result<Answer, Failure>>) -> Answer {
        Answer::from(ended.unwrap_or(Err(Failure::Unanswered)))
    }
}
