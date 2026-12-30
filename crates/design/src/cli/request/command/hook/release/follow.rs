use file_ports::Location;
use gh_ports::{BodyEdit, CheckedOutPull, CommitSha, Compare, Compared, PullBody, PullNumber};
use git_ports::{CurrentBranch, OriginRemote};
use invariants::Ignoring;
use machine::{Edge, Ended, State};
use machine_derive::{Asking, Next};

use super::super::reply::Reply;
use crate::cli::failure::Failure;
use crate::cli::request::Origin;
use crate::cli::request::ignored::Ignored;
use crate::{HookEvent, Outcome};

#[derive(Debug, Default)]
pub struct Respelled(Vec<PullNumber>);

#[derive(json_derive::Foreign, Debug, serde::Deserialize)]
pub struct Described {
    number: PullNumber,
    #[serde(rename = "headRefOid")]
    head: CommitSha,
    body: PullBody,
}

#[derive(Debug)]
pub struct Pushes(Vec<Location>);

#[derive(Next, Debug)]
pub enum Pushing {
    Done(Ended<Result<Reply, Failure>>),
    Locating(Locating),
    Describing(Describing),
    Respelling(Respelling),
    Spelling(Spelling),
}

impl Edge<Respelled> for Pushes {
    type Next = Pushing;

    fn take(self, respelled: Respelled) -> Pushing {
        let Pushes(places) = self;
        match places.split_first() {
            Some((place, rest)) => {
                let branch = CurrentBranch::new(place.clone());
                let remote = OriginRemote::new(place.clone());
                let pushes = Pushes(rest.to_vec());
                Pushing::Locating(Locating { branch, remote, pushes, respelled, place: place.clone() })
            }
            None => Pushing::Done(Ended::new(Ok(Reply::Pass(respelled.outcome())))),
        }
    }
}

#[derive(Asking, Debug)]
pub struct Locating {
    #[asks]
    branch: CurrentBranch,
    #[asks]
    remote: OriginRemote,
    pushes: Pushes,
    respelled: Respelled,
    place: Location,
}

#[derive(Asking, Debug)]
pub struct Describing {
    #[asks]
    viewed: CheckedOutPull<Described>,
    pushes: Pushes,
    respelled: Respelled,
    origin: Origin,
}

#[derive(Asking, Debug)]
pub struct Respelling {
    #[asks]
    ahead: Compare,
    pushes: Pushes,
    respelled: Respelled,
    origin: Origin,
    described: Described,
}

#[derive(Asking, Debug)]
pub struct Spelling {
    #[asks]
    edit: BodyEdit,
    pushes: Pushes,
    respelled: Respelled,
}

impl State for Locating {
    type Next = Pushing;

    fn next(self, LocatingAsks { branch: current, remote }: Self::Answer) -> Pushing {
        let Locating { pushes, respelled, place, .. } = self;
        let named = current.ignoring(Ignored::Unrespelled).and_then(|printed| printed.into_iter().next());
        match (named, remote.ignoring(Ignored::Unrespelled)) {
            (Some(branch), Some(repository)) => {
                let origin = Origin::new(place, repository);
                Pushing::Describing(Describing { viewed: origin.checked_out(branch), pushes, respelled, origin })
            }
            (None, _) | (_, None) => pushes.take(respelled),
        }
    }
}

impl State for Describing {
    type Next = Pushing;

    fn next(self, viewed: Self::Answer) -> Pushing {
        let Describing { pushes, respelled, origin, .. } = self;
        match viewed.ignoring(Ignored::Unrespelled) {
            Some(described) => {
                let ahead = origin.ahead(described.head);
                Pushing::Respelling(Respelling { ahead, pushes, respelled, origin, described })
            }
            None => pushes.take(respelled),
        }
    }
}

impl State for Respelling {
    type Next = Pushing;

    fn next(self, compared: Self::Answer) -> Pushing {
        let Respelling { pushes, respelled, origin, described, .. } = self;
        let cites = compared.ignoring(Ignored::Unrespelled).map(Compared::cites);
        let citing = cites.filter(|cited| cited.details().next().is_some());
        match citing.map(|cited| PullBody::generated(&cited)).filter(|generated| *generated != described.body) {
            Some(generated) => {
                let edit = origin.editing(described.number, generated);
                Pushing::Spelling(Spelling { edit, pushes, respelled: respelled.with(described.number) })
            }
            None => pushes.take(respelled),
        }
    }
}

impl State for Spelling {
    type Next = Pushing;

    fn next(self, _edited: Self::Answer) -> Pushing {
        let Spelling { pushes, respelled, .. } = self;
        pushes.take(respelled)
    }
}

impl FromIterator<Location> for Pushes {
    fn from_iter<Placed: IntoIterator<Item = Location>>(places: Placed) -> Pushes {
        Pushes(places.into_iter().collect())
    }
}

impl Respelled {
    fn outcome(&self) -> Outcome {
        self.0.first().map_or(Outcome::Hooked(HookEvent::PostToolUse), |_pull| Outcome::Respelled)
    }

    fn with(self, pull: PullNumber) -> Respelled {
        Respelled(self.0.into_iter().chain([pull]).collect())
    }
}
