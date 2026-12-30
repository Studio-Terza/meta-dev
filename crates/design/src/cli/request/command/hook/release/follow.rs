use file_ports::Location;
use gh_ports::{BodyEdit, CheckedOutPull, CommitSha, Compare, Compared, PullBody, PullNumber};
use git_ports::{CurrentBranch, OriginRemote};
use invariants::Ignoring;
use machine::{Driven, Edge, State};
use machine_derive::{Asking, Next};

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
pub struct Pushes<K> {
    places: Vec<Location>,
    then: K,
}

#[derive(Next, Debug)]
pub enum Pushing<K: Edge<Respelled>>
where
    K::Next: Driven,
{
    Done(K::Next),
    Locating(Locating<K>),
    Describing(Describing<K>),
    Respelling(Respelling<K>),
    Spelling(Spelling<K>),
}

impl<K: Edge<Respelled>> Edge<Respelled> for Pushes<K>
where
    K::Next: Driven,
{
    type Next = Pushing<K>;

    fn take(self, respelled: Respelled) -> Pushing<K> {
        let Pushes { places, then } = self;
        match places.split_first() {
            Some((place, rest)) => {
                let branch = CurrentBranch::new(place.clone());
                let remote = OriginRemote::new(place.clone());
                let pushes = Pushes { places: rest.to_vec(), then };
                Pushing::Locating(Locating { branch, remote, pushes, respelled, place: place.clone() })
            }
            None => Pushing::Done(then.take(respelled)),
        }
    }
}

#[derive(Asking, Debug)]
pub struct Locating<K: Edge<Respelled>>
where
    K::Next: Driven,
{
    #[asks]
    branch: CurrentBranch,
    #[asks]
    remote: OriginRemote,
    pushes: Pushes<K>,
    respelled: Respelled,
    place: Location,
}

#[derive(Asking, Debug)]
pub struct Describing<K: Edge<Respelled>>
where
    K::Next: Driven,
{
    #[asks]
    viewed: CheckedOutPull<Described>,
    pushes: Pushes<K>,
    respelled: Respelled,
    origin: Origin,
}

#[derive(Asking, Debug)]
pub struct Respelling<K: Edge<Respelled>>
where
    K::Next: Driven,
{
    #[asks]
    ahead: Compare,
    pushes: Pushes<K>,
    respelled: Respelled,
    origin: Origin,
    described: Described,
}

#[derive(Asking, Debug)]
pub struct Spelling<K: Edge<Respelled>>
where
    K::Next: Driven,
{
    #[asks]
    edit: BodyEdit,
    pushes: Pushes<K>,
    respelled: Respelled,
}

impl<K: Edge<Respelled>> State for Locating<K>
where
    K::Next: Driven,
{
    type Next = Pushing<K>;

    fn next(self, LocatingAsks { branch: current, remote }: Self::Answer) -> Pushing<K> {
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

impl<K: Edge<Respelled>> State for Describing<K>
where
    K::Next: Driven,
{
    type Next = Pushing<K>;

    fn next(self, viewed: Self::Answer) -> Pushing<K> {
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

impl<K: Edge<Respelled>> State for Respelling<K>
where
    K::Next: Driven,
{
    type Next = Pushing<K>;

    fn next(self, compared: Self::Answer) -> Pushing<K> {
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

impl<K: Edge<Respelled>> State for Spelling<K>
where
    K::Next: Driven,
{
    type Next = Pushing<K>;

    fn next(self, _edited: Self::Answer) -> Pushing<K> {
        let Spelling { pushes, respelled, .. } = self;
        pushes.take(respelled)
    }
}

impl<K> Pushes<K> {
    pub fn new(places: Vec<Location>, then: K) -> Pushes<K> {
        Pushes { places, then }
    }
}

impl Respelled {
    pub fn outcome(&self) -> Outcome {
        self.0.first().map_or(Outcome::Hooked(HookEvent::PostToolUse), |_pull| Outcome::Respelled)
    }

    fn with(self, pull: PullNumber) -> Respelled {
        Respelled(self.0.into_iter().chain([pull]).collect())
    }
}
