use console_ports::{Answer, Argument, Shown};
use dispatch_ports::{Call, Fan};
use file_ports::Files;
use machine::{Answered, Answerer, Crew, Driven, Ended, Played, Tape, Unstored};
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

#[derive(strum::IntoStaticStr, strum::VariantArray, Clone, Copy, Debug, PartialEq, Eq)]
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

#[derive(strum::IntoStaticStr, strum::VariantArray, Clone, Copy, Debug, PartialEq, Eq)]
enum Since {
    #[strum(serialize = "--since")]
    Mark,
}

impl Cli {
    #[must_use]
    pub fn from_args(arguments: &[Argument]) -> Cli {
        let [first, given @ ..] = arguments else { return Cli::Usage };
        match (first.named::<Verb>(), given) {
            (Some(Verb::Timed), [limits, stage, flag, mark, program, rest @ ..])
                if flag.named() == Some(Since::Mark) =>
            {
                Cli::Timed(Timed::new([limits, stage], Some(mark), program, rest))
            }
            (Some(Verb::Timed), [limits, stage, program, rest @ ..]) => {
                Cli::Timed(Timed::new([limits, stage], None, program, rest))
            }
            (Some(Verb::Plan), [workspace, diff, changed, base, head, unselected, shards, output]) => {
                let files = [workspace, diff, changed, base, head, unselected, shards, output];
                Cli::Plan(Plan::new(files.map(Cli::file)))
            }
            (Some(Verb::Sweep), [workspace, count, unselected, shards, output]) => match Cli::count(count) {
                Some(holding) => {
                    Cli::Sweep(Sweep::new(Cli::file(workspace), holding, [unselected, shards, output].map(Cli::file)))
                }
                None => Cli::Usage,
            },
            (Some(Verb::Shard), [bearing, shards, held, carried, output]) => {
                match (bearing.named::<Bearing>(), Cli::count(held)) {
                    (Some(borne), Some(holding)) => {
                        Cli::Shard(Shard::new(borne, [shards, carried, output].map(Cli::file), holding))
                    }
                    _unread => Cli::Usage,
                }
            }
            (Some(Verb::Kills), [report, shards @ ..]) if !shards.is_empty() => {
                Cli::Kills(Kills::new(Cli::file(report), shards.iter().map(Cli::file).collect()))
            }
            (Some(Verb::Cone), [base, head, changed, output]) => {
                Cli::Cone(Cone::new([base, head, changed, output].map(Cli::file)))
            }
            (Some(Verb::Budgets), [limits, metadata, timings]) => {
                Cli::Budgets(Budgets::new([limits, metadata, timings].map(Cli::file)))
            }
            (Some(Verb::Suites), [limits, metadata, artifacts, cone @ ..]) => Cli::Suites(Suites::new(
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
        let unstored = run.port(Unstored);
        let crew = Crew::new(&wall, &programs, &said, files, &unstored);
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
