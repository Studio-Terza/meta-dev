use std::str::FromStr;

use console_ports::{Answer, Argument, Shown};
use dispatch_ports::{Call, Fan};
use file_ports::Files;
use grammar::Whole;
use machine::{Answered, Crew, Driven, Ended, File, Played, Tape, Unstored};
use machine_derive::Next;
use newtype::Newtype;
use port_core::{Run, Serve};
use timer_ports::{Now, Pause, Wall};

use crate::budgets::Budgets;
use crate::cone::{Cone, Crate};
use crate::failure::Failure;
use crate::kills::Kills;
use crate::mutants::Plan;
use crate::named::{Count, Program, StageName, Word};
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
        let said = |argument: &Argument| argument.as_os_str().to_string_lossy().into_owned();
        Cli(match named {
            Some((Some(Cli::TIMED), [limits, stage, given @ ..])) => {
                let (since, run) = match given {
                    [flag, mark, run @ ..] if !run.is_empty() && flag.as_os_str() == Cli::SINCE => {
                        (Some(mark.into()), run)
                    }
                    run => (None, run),
                };
                run.split_first().map_or_else(usage, |(program, rest)| {
                    Command::Timed(Timed {
                        limits: limits.into(),
                        stage: StageName::new(said(stage)),
                        since,
                        program: Program::new(said(program)),
                        arguments: rest.iter().map(said).map(Word::new).collect(),
                    })
                })
            }
            Some((Some(Cli::PLAN), [workspace, diff, changed, base, head, unselected, shards, output])) => {
                Command::Plan(Plan {
                    workspace: workspace.into(),
                    diff: diff.into(),
                    changed: changed.into(),
                    base: base.into(),
                    head: head.into(),
                    unselected: unselected.into(),
                    shards: shards.into(),
                    output: output.into(),
                })
            }
            Some((Some(Cli::SWEEP), [workspace, count, carried, shards, output])) => {
                Cli::spelled(count).map_or_else(usage, |held| {
                    Command::Sweep(Sweep {
                        workspace: vec![workspace.into()],
                        count: Count::new(held),
                        carried: carried.into(),
                        shards: shards.into(),
                        output: output.into(),
                    })
                })
            }
            Some((Some(Cli::SHARD), [bearing, shards, count, carried, output])) => {
                Cli::spelled(bearing).zip(Cli::spelled(count)).map_or_else(usage, |(borne, held)| {
                    Command::Shard(Shard {
                        shards: shards.into(),
                        carried: carried.into(),
                        bearing: borne,
                        held: Count::new(held),
                        output: output.into(),
                    })
                })
            }
            Some((Some(Cli::KILLS), [report, first, rest @ ..])) => {
                Command::Kills(Kills::new(report.into(), first.into(), rest.iter().map(File::from)))
            }
            Some((Some(Cli::CONE), [base, head, changed, output])) => Command::Cone(Cone {
                base: base.into(),
                head: head.into(),
                changed: changed.into(),
                output: output.into(),
            }),
            Some((Some(Cli::BUDGETS), [limits, metadata, timings])) => {
                Command::Budgets(Budgets { limits: limits.into(), metadata: metadata.into(), timings: timings.into() })
            }
            Some((Some(Cli::SUITES), [limits, metadata, artifacts, cone @ ..])) => Command::Suites(Suites {
                limits: limits.into(),
                metadata: metadata.into(),
                artifacts: artifacts.into(),
                cone: cone.iter().map(said).map(Crate::new).collect(),
            }),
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
