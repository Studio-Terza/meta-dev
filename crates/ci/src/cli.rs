use std::str::FromStr;

use console_ports::{Answer, Argument, Shown};
use dispatch_ports::{Call, Fan};
use file_ports::Files;
use grammar::Whole;
use machine::{Answered, Crew, Driven, Ended, Played, Tape, Unstored};
use machine_derive::Next;
use port_core::{Run, Serve};
use timer_ports::{Now, Pause, Wall};

use crate::budgets::Budgets;
use crate::cone::{Cone, Crate};
use crate::failure::Failure;
use crate::kills::Kills;
use crate::mutants::Plan;
use crate::named::{Count, File};
use crate::shard::Shard;
use crate::suites::Suites;
use crate::sweep::Sweep;
use crate::timed::Timed;
use crate::transform::Reading;

#[derive(Debug)]
pub struct Cli(Command);

#[derive(Next, Debug)]
enum Command {
    Timed(Timed),
    Plan(Reading<Plan>),
    Sweep(Sweep),
    Shard(Shard),
    Kills(Kills),
    Cone(Reading<Cone>),
    Budgets(Reading<Budgets>),
    Suites(Suites),
    Usage(Ended<Result<Answer, Failure>>),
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
        let usage = || Command::Usage(Ended(Err(Failure::Usage)));
        Cli(match named {
            Some((Some(Cli::TIMED), [limits, stage, flag, mark, program, rest @ ..]))
                if flag.as_os_str() == Cli::SINCE =>
            {
                Command::Timed(Timed::new([limits, stage], Some(mark), program, rest))
            }
            Some((Some(Cli::TIMED), [limits, stage, program, rest @ ..])) => {
                Command::Timed(Timed::new([limits, stage], None, program, rest))
            }
            Some((Some(Cli::PLAN), [workspace, diff, changed, base, head, unselected, shards, output])) => {
                let files = [workspace, diff, changed, base, head, unselected, shards, output];
                Command::Plan(Reading::from(Plan::new(files.map(File::from))))
            }
            Some((Some(Cli::SWEEP), [workspace, count, unselected, shards, output])) => match Cli::spelled(count) {
                Some(held) => Command::Sweep(Sweep::new(
                    File::from(workspace),
                    Count::new(held),
                    [unselected, shards, output].map(File::from),
                )),
                None => usage(),
            },
            Some((Some(Cli::SHARD), [bearing, shards, count, carried, output])) => {
                match (Cli::spelled(bearing), Cli::spelled(count)) {
                    (Some(borne), Some(held)) => {
                        Command::Shard(Shard::new(borne, [shards, carried, output].map(File::from), Count::new(held)))
                    }
                    _unread => usage(),
                }
            }
            Some((Some(Cli::KILLS), [report, first, rest @ ..])) => {
                Command::Kills(Kills::new(File::from(report), File::from(first), rest.iter().map(File::from)))
            }
            Some((Some(Cli::CONE), [base, head, changed, output])) => {
                Command::Cone(Reading::from(Cone::new([base, head, changed, output].map(File::from))))
            }
            Some((Some(Cli::BUDGETS), [limits, metadata, timings])) => {
                Command::Budgets(Reading::from(Budgets::new([limits, metadata, timings].map(File::from))))
            }
            Some((Some(Cli::SUITES), [limits, metadata, artifacts, cone @ ..])) => Command::Suites(Suites::new(
                [limits, metadata, artifacts].map(File::from),
                cone.iter().map(|member| Crate::new(member.as_os_str().to_string_lossy().into_owned())).collect(),
            )),
            _ => usage(),
        })
    }

    fn spelled<Spelled: FromStr>(argument: &Argument) -> Option<Spelled> {
        argument.as_os_str().to_str().and_then(Whole::spelled)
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
        Cli::answered(crew.played(|tape| self.0.driven(tape)).ended)
    }

    #[must_use]
    pub fn recorded(self, start: Wall, answers: &[Answered]) -> Played<Answer> {
        let Played { asked, ended } = self.0.driven(Tape::new(start, answers));
        Played { asked, ended: Some(Cli::answered(ended)) }
    }

    fn answered(ended: Option<Result<Answer, Failure>>) -> Answer {
        Answer::answered(ended.unwrap_or(Err(Failure::Unanswered)))
    }
}
