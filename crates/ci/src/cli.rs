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
        let named = arguments.split_first().map(|(name, given)| (name.as_os_str().to_str(), given));
        match named {
            Some((Some(Cli::TIMED), [limits, stage, flag, mark, program, rest @ ..]))
                if flag.as_os_str() == Cli::SINCE =>
            {
                Cli::Timed(Timed::new([limits, stage], Some(mark), program, rest))
            }
            Some((Some(Cli::TIMED), [limits, stage, program, rest @ ..])) => {
                Cli::Timed(Timed::new([limits, stage], None, program, rest))
            }
            Some((Some(Cli::PLAN), [workspace, diff, changed, reach, base, head, unselected, shards, output])) => {
                let files = [workspace, diff, changed, reach, base, head, unselected, shards, output];
                Cli::Plan(Plan::new(files.map(File::argued)))
            }
            Some((Some(Cli::SWEEP), [workspace, count, unselected, shards, output])) => match Cli::count(count) {
                Some(holding) => Cli::Sweep(Sweep::new(
                    File::argued(workspace),
                    holding,
                    [unselected, shards, output].map(File::argued),
                )),
                None => Cli::Usage,
            },
            Some((Some(Cli::SHARD), [bearing, shards, held, carried, output])) => {
                match (Bearing::read(bearing), Cli::count(held)) {
                    (Some(borne), Some(holding)) => {
                        Cli::Shard(Shard::new(borne, [shards, carried, output].map(File::argued), holding))
                    }
                    _unread => Cli::Usage,
                }
            }
            Some((Some(Cli::KILLS), [report, shards @ ..])) if !shards.is_empty() => {
                Cli::Kills(Kills::new(File::argued(report), shards.iter().map(File::argued).collect()))
            }
            Some((Some(Cli::CONE), [base, head, changed, output])) => {
                Cli::Cone(Cone::new([base, head, changed, output].map(File::argued)))
            }
            Some((Some(Cli::BUDGETS), [limits, metadata, timings])) => {
                Cli::Budgets(Budgets::new([limits, metadata, timings].map(File::argued)))
            }
            Some((Some(Cli::SUITES), [limits, metadata, artifacts, cone @ ..])) => Cli::Suites(Suites::new(
                [limits, metadata, artifacts].map(File::argued),
                cone.iter().map(|member| Crate::new(member.as_os_str().to_string_lossy().into_owned())).collect(),
            )),
            _ => Cli::Usage,
        }
    }

    fn count(argument: &Argument) -> Option<Count> {
        match argument.as_os_str().to_string_lossy().parse() {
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
