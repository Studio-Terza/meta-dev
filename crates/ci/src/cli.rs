use console_ports::{Answer, Argument, ConsoleFiller};
use dispatch_ports::ShellFiller;
use file_ports::Files;
use machine::{Answered, Crew, Driven, Ended, Played, Tape};
use port_core::Run;
use timer_ports::{ClockFiller, Wall};

use crate::failure::Failure;
use crate::kills::Kills;
use crate::mutants::Plan;
use crate::named::File;
use crate::timed::Timed;

#[derive(Clone, Debug)]
pub enum Cli {
    Timed(Timed),
    Plan(Plan),
    Kills(Kills),
    Usage,
}

impl Cli {
    const TIMED: &'static str = "timed";
    const PLAN: &'static str = "mutants-plan";
    const KILLS: &'static str = "kill-matrix";
    const SINCE: &'static str = "--since";

    #[must_use]
    pub fn from_args(arguments: &[Argument]) -> Cli {
        match arguments {
            [name, limits, stage, flag, mark, program, rest @ ..] if name == Cli::TIMED && flag == Cli::SINCE => {
                Cli::Timed(Timed::new([limits, stage], Some(mark), program, rest))
            }
            [name, limits, stage, program, rest @ ..] if name == Cli::TIMED => {
                Cli::Timed(Timed::new([limits, stage], None, program, rest))
            }
            [name, workspace, diff, changed, reach, unselected, output] if name == Cli::PLAN => {
                Cli::Plan(Plan::new([workspace, diff, changed, reach, unselected, output].map(Cli::file)))
            }
            [name, report, goldens, shards @ ..] if name == Cli::KILLS && !shards.is_empty() => {
                Cli::Kills(Kills::new(Cli::file(report), Cli::file(goldens), shards.iter().map(Cli::file).collect()))
            }
            _ => Cli::Usage,
        }
    }

    fn file(argument: &Argument) -> File {
        File::new(argument.path())
    }

    pub fn answer(
        self,
        files: &impl Files,
        clock: impl ClockFiller,
        shell: impl ShellFiller,
        console: impl ConsoleFiller,
    ) -> Answer {
        let run = Run::root();
        let wall = run.port(clock);
        let programs = run.port(shell);
        let said = run.port(console);
        let crew = Crew::new(&wall, &programs, &said, files);
        Cli::answered(crew.played(|tape| self.clone().played(tape)).ended)
    }

    #[must_use]
    pub fn recorded(self, start: Wall, answers: &[Answered]) -> Played<Answer> {
        let Played { asked, ended } = self.played(Tape::new(start, answers));
        Played { asked, ended: Some(Cli::answered(ended)) }
    }

    fn played(self, tape: Tape<'_>) -> Played<Result<Answer, Failure>> {
        match self {
            Cli::Timed(timed) => timed.played(tape),
            Cli::Plan(plan) => plan.played(tape),
            Cli::Kills(kills) => kills.played(tape),
            Cli::Usage => Ended(Err(Failure::Usage)).driven(tape),
        }
    }

    fn answered(ended: Option<Result<Answer, Failure>>) -> Answer {
        Answer::answered(ended.unwrap_or(Err(Failure::Unanswered)))
    }
}
