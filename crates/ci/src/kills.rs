mod log;
mod outcomes;
mod report;

pub(crate) use log::{Binary, BinaryName, Package};
pub(crate) use outcomes::Mutant;
pub(crate) use report::Reach;

use std::collections::BTreeSet;
use std::process::ExitCode;

use console_ports::{Answer, Shown};
use file_ports::Text;
use json_ports::Json;
use machine::{Driven, Ended, Next, Played, Read, Refusal, Tape, Write, Written, steps};
use pipeline::Pipeline;

use crate::failure::Failure;
use crate::kills::log::Test;
use crate::kills::outcomes::{Outcome, Ran, Shard};
use crate::kills::report::{Matrix, Report};
use crate::named::File;

#[derive(Clone, Debug)]
pub struct Kills {
    report: File,
    goldens: File,
    shards: Vec<File>,
}

#[derive(Debug)]
struct KillMatrix {
    goldens: BTreeSet<Test>,
}

#[derive(Debug)]
struct Reported {
    json: Shown,
    summary: Shown,
}

#[derive(Debug)]
struct Gathered {
    kills: Kills,
    goldens: BTreeSet<Test>,
    outcomes: Vec<Outcome>,
    ran: Vec<Ran>,
}

#[derive(State, Debug)]
#[state(to = Followed, by = Listing::listed)]
struct Listing {
    #[asks]
    read: Read,
    kills: Kills,
}

#[derive(Next, Debug)]
enum Followed {
    Opening(Opening),
    Logging(Logging),
    Reporting(Reporting),
    Ended(Ended<Result<Answer, Failure>>),
}

impl Kills {
    pub(crate) fn new(report: File, goldens: File, shards: Vec<File>) -> Kills {
        Kills { report, goldens, shards }
    }

    pub(crate) fn played(self, tape: Tape<'_>) -> Played<Result<Answer, Failure>> {
        Listing { read: Read(self.goldens.asked()), kills: self }.driven(tape)
    }
}

impl Listing {
    fn listed(self, read: Result<Text, Refusal>) -> Followed {
        let Listing { kills, .. } = self;
        let path = kills.goldens.clone();
        let listed = read.map_err(|said| Failure::Unreadable { path: path.clone(), said }).and_then(|text| {
            Json::read::<BTreeSet<Test>>(text.read()).map_err(|source| Failure::Goldens { path, source })
        });
        match listed {
            Ok(goldens) => Gathered { kills, goldens, outcomes: Vec::new(), ran: Vec::new() }.following(),
            Err(failure) => Followed::Ended(Ended(Err(failure))),
        }
    }
}

#[steps]
impl Gathered {
    fn following(self) -> Followed {
        let Gathered { kills, goldens, outcomes, ran } = self;
        let current = kills.shards.first().cloned();
        match (outcomes.split_first(), current) {
            (Some((outcome, rest)), Some(directory)) => {
                let file = outcome.log(&directory);
                Followed::Logging(Logging {
                    read: Read(file.asked()),
                    file,
                    outcome: outcome.clone(),
                    gathered: Gathered { kills, goldens, outcomes: rest.to_vec(), ran },
                })
            }
            (None, Some(directory)) => {
                let file = Shard::listing(&directory);
                let read = Read(file.asked());
                Followed::Opening(Opening { read, file, gathered: Gathered { kills, goldens, outcomes, ran } })
            }
            (_, None) => match (KillMatrix { goldens }).run(ran) {
                Ok(Reported { json, summary }) => {
                    let write = Write(kills.report.asked(), Text::new(json.read().to_owned()));
                    Followed::Reporting(Reporting { write, file: kills.report, summary })
                }
                Err(failure) => Followed::Ended(Ended(Err(failure))),
            },
        }
    }

    fn opened(self, outcomes: Vec<Outcome>) -> Followed {
        let Gathered { kills, goldens, ran, .. } = self;
        let shards = if outcomes.is_empty() { kills.shards.into_iter().skip(1).collect() } else { kills.shards };
        Gathered { kills: Kills { shards, ..kills }, goldens, outcomes, ran }.following()
    }

    #[asks(read: Read)]
    fn opening(file: File, gathered: Gathered, read: Result<Text, Refusal>) -> Followed {
        let listed = read
            .map_err(|said| Failure::Unreadable { path: file.clone(), said })
            .and_then(|text| Shard::outcomes(file, &text));
        match listed {
            Ok(outcomes) => gathered.opened(outcomes),
            Err(failure) => Followed::Ended(Ended(Err(failure))),
        }
    }

    #[asks(read: Read)]
    fn logging(file: File, outcome: Outcome, gathered: Gathered, read: Result<Text, Refusal>) -> Followed {
        match read {
            Ok(text) => {
                let Gathered { kills, goldens, outcomes, ran } = gathered;
                let logged = ran.into_iter().chain([outcome.ran(&text)]).collect();
                Gathered { kills, goldens, outcomes: Vec::new(), ran: logged }.opened(outcomes)
            }
            Err(said) => Followed::Ended(Ended(Err(Failure::Unreadable { path: file, said }))),
        }
    }

    #[asks(write: Write)]
    fn reporting(file: File, summary: Shown, written: Result<Written, Refusal>) -> Ended<Result<Answer, Failure>> {
        let answered = written.map(|Written| Answer::new(ExitCode::SUCCESS).showing(summary));
        Ended(answered.map_err(|said| Failure::Unwritable { path: file, said }))
    }
}

impl Pipeline for KillMatrix {
    type Unit = Ran;
    type Parsed = Matrix;
    type Measured = Report;
    type Act = Result<Reported, Failure>;

    fn parsed(&self, ran: Ran) -> Matrix {
        Matrix::of(&ran)
    }

    fn measured(&self, matrix: Matrix) -> Report {
        Report::judged(&matrix, &self.goldens)
    }

    fn act(&self, report: Report) -> Result<Reported, Failure> {
        let json = Json::Pretty.written(&report).map_err(Failure::Unserialized)?;
        Ok(Reported { json: Shown::said(format_args!("{json}\n")), summary: Shown::said(format_args!("{report}\n")) })
    }
}
