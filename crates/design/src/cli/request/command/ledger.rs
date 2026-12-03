mod activity;
mod turns;
mod value;

use design_messages::{CallSpent, Day, DayCalls, DayTools, PlaceTrailers, Reach, ToolSpent, Trailered};
use file_ports::Text;
use machine::{Edge, Ended, Fetch, File, List, Next, Read, Refusal, steps};

use super::super::persistence::Persistence;
use super::super::{Ground, Kept, Local, Place, Transcripts};
use super::ingest::{Ingest, Listing, Survey, Tally};
use crate::Outcome;
use crate::cli::failure::Failure;
use crate::cli::request::bars::Barred;
use crate::cli::uttered::Uttered;
use turns::Ledger;
use value::Places;

#[derive(Debug, Edge)]
#[edge(on = Result<Tally, Failure>, to = Tallied, by = Spending::tallied)]
pub struct Spending {
    day: Option<Day>,
    specs: Option<Place>,
}

#[derive(Debug)]
pub struct Spent {
    calls: Vec<CallSpent>,
    tools: Vec<ToolSpent>,
    places: Places,
}

#[derive(Next, Debug)]
pub enum Surveyed {
    Listing(Listing<Spending>),
    Ended(Ended<Result<Uttered, Failure>>),
}

#[derive(Next, Debug)]
pub enum Tallied {
    Querying(Querying),
    Ended(Ended<Result<Uttered, Failure>>),
}

#[derive(Next, Debug)]
pub enum Queried {
    Valuing(Valuing),
    Ended(Ended<Result<Uttered, Failure>>),
}

#[steps]
impl Spending {
    pub fn begun(ground: &Ground<'_>, day: Option<Day>) -> Surveying {
        Surveying {
            local: Read(ground.kept(Kept::Local).file()),
            projects: ground.listing(Transcripts::Every),
            workspace: ground.listing(Transcripts::Workspace),
            home: ground.resolved(&super::super::Given::default()),
            day,
        }
    }

    #[asks(local: Read, projects: List)]
    pub fn surveying(
        workspace: List,
        home: Place,
        day: Option<Day>,
        local: Result<Text, Refusal>,
        listed: Result<Vec<File>, Refusal>,
    ) -> Surveyed {
        let List(own) = workspace;
        let specs = Local::heard(local).specs.zip(Some(home)).map(|(folder, at)| at.joined(&folder));
        match listed {
            Ok(projects) => {
                let surveys = projects
                    .into_iter()
                    .map(|project| {
                        let reach = if project == own { Reach::Workspace } else { Reach::Foreign };
                        Survey::new(List(project), reach)
                    })
                    .collect();
                Surveyed::Listing(Ingest::over(surveys, Persistence::File, Spending { day, specs }))
            }
            Err(refused) => Surveyed::Ended(Ended(Err(Failure::Refused(refused)))),
        }
    }

    fn tallied(self, tally: Result<Tally, Failure>) -> Tallied {
        match tally {
            Ok(_tally) => Tallied::Querying(Querying {
                calls: Fetch(DayCalls::from(self.day.clone())),
                tools: Fetch(DayTools::from(self.day)),
                trailers: Fetch(PlaceTrailers),
                specs: self.specs,
            }),
            Err(failure) => Tallied::Ended(Ended(Err(failure))),
        }
    }

    #[asks(calls: Fetch<DayCalls>, tools: Fetch<DayTools>, trailers: Fetch<PlaceTrailers>)]
    pub fn querying(
        specs: Option<Place>,
        calls: Result<Vec<CallSpent>, Refusal>,
        tools: Result<Vec<ToolSpent>, Refusal>,
        trailers: Result<Vec<Trailered>, Refusal>,
    ) -> Queried {
        let fetched =
            calls.and_then(|called| Ok(Spent { calls: called, tools: tools?, places: Places::of(&trailers?) }));
        match fetched {
            Ok(spent) => {
                let files = specs.map_or_default(|at| {
                    spent.places.files().iter().map(|file| Read(at.joined(file).file())).collect()
                });
                Queried::Valuing(Valuing { files, spent })
            }
            Err(refused) => Queried::Ended(Ended(Err(Failure::Refused(refused)))),
        }
    }

    #[asks(files: Vec<Read>)]
    pub fn valuing(spent: Spent, read: Vec<Result<Text, Refusal>>) -> Ended<Result<Uttered, Failure>> {
        let Spent { calls, tools, places } = spent;
        let ledger = Ledger::of(&calls, &tools, &places, &Barred::specs(read));
        Ended(Ok(Uttered::new(ledger.shown(), Ok(Outcome::Ledgered))))
    }
}
