use console_ports::{Answer, Argument, Shown};
use dispatch_ports::{Call, Fan};
use file_ports::Files;
use machine::{Answered, Answerer, Crew, Driven, Ended, Played, Tape};
use port_core::{Run, Serve};
use timer_ports::{Now, Pause, Wall};

use crate::budgets::Budgets;
use crate::cone::{Cone, Crate};
use crate::failure::Failure;
use crate::kills::Kills;
use crate::mutants::Plan;
use crate::named::{Count, File};
use crate::shard::{Bearing, Shard};
use crate::suites::Suites;
use crate::sweep::Sweep;
use crate::timed::Timed;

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

impl Cli {
    const TIMED: &'static str = "timed";
    const PLAN: &'static str = "mutants-plan";
    const SWEEP: &'static str = "mutants-sweep";
    const SHARD: &'static str = "mutants-shard";
    const KILLS: &'static str = "kill-matrix";
    const CONE: &'static str = "cone";
    const BUDGETS: &'static str = "crate-budgets";
    const SUITES: &'static str = "crate-tests";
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
            [name, workspace, diff, changed, reach, base, head, unselected, shards, output] if name == Cli::PLAN => {
                let files = [workspace, diff, changed, reach, base, head, unselected, shards, output];
                Cli::Plan(Plan::new(files.map(Cli::file)))
            }
            [name, workspace, head, count, unselected, shards, output] if name == Cli::SWEEP => {
                match Cli::count(count) {
                    Some(holding) => Cli::Sweep(Sweep::new(
                        [workspace, head].map(Cli::file),
                        holding,
                        [unselected, shards, output].map(Cli::file),
                    )),
                    None => Cli::Usage,
                }
            }
            [name, bearing, shards, held, carried, output] if name == Cli::SHARD => {
                match (Bearing::read(bearing), Cli::count(held)) {
                    (Some(borne), Some(holding)) => {
                        Cli::Shard(Shard::new(borne, [shards, carried, output].map(Cli::file), holding))
                    }
                    _unread => Cli::Usage,
                }
            }
            [name, report, shards @ ..] if name == Cli::KILLS && !shards.is_empty() => {
                Cli::Kills(Kills::new(Cli::file(report), shards.iter().map(Cli::file).collect()))
            }
            [name, base, head, changed, output] if name == Cli::CONE => {
                Cli::Cone(Cone::new([base, head, changed, output].map(Cli::file)))
            }
            [name, limits, metadata, timings] if name == Cli::BUDGETS => {
                Cli::Budgets(Budgets::new([limits, metadata, timings].map(Cli::file)))
            }
            [name, limits, metadata, artifacts, cone @ ..] if name == Cli::SUITES => Cli::Suites(Suites::new(
                [limits, metadata, artifacts].map(Cli::file),
                cone.iter().map(|named| Crate::new(named.lossy())).collect(),
            )),
            _ => Cli::Usage,
        }
    }

    fn file(argument: &Argument) -> File {
        File::new(argument.path())
    }

    fn count(argument: &Argument) -> Option<Count> {
        match argument.lossy().parse() {
            Ok(held) => Some(Count::new(held)),
            Err(_unread) => None,
        }
    }

    pub fn answer(
        self,
        files: &impl Files,
        clock: impl Serve<Now> + Serve<Pause>,
        shell: impl Serve<Call> + Serve<Fan>,
        console: impl Serve<Shown>,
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
        Answer::answered(ended.unwrap_or(Err(Failure::Unanswered)))
    }
}
