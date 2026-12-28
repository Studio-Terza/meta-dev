use gh_ports::{BodyEdit, CheckedOutPull, Compare, Compared, Described, PullBody, PullNumber};
use git_ports::{CurrentBranch, OriginRemote};
use invariants::Ignoring;
use machine::{Both, Driven, Edge, Request, State};
use machine_derive::{Asking, Next};
use newtype::Wrapping;

use crate::cli::request::ignored::Ignored;
use crate::cli::request::{Origin, Place};

#[derive(Debug, Default)]
pub struct Respelled(pub Vec<PullNumber>);

#[derive(Debug)]
pub struct Pushes<K> {
    pub places: Vec<Place>,
    pub then: K,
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
                let branch = CurrentBranch { directory: place.inner().clone() };
                let remote = OriginRemote { directory: place.inner().clone() };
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
    place: Place,
}

#[derive(Asking, Debug)]
pub struct Describing<K: Edge<Respelled>>
where
    K::Next: Driven,
{
    #[asks]
    viewed: CheckedOutPull,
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

    fn next(self, Both(current, remote): <Self::Asks as Request>::Answer) -> Pushing<K> {
        let Locating { pushes, respelled, place, .. } = self;
        match (current.ignoring(Ignored::Unrespelled), remote.ignoring(Ignored::Unrespelled)) {
            (Some(branch), Some(repository)) => {
                let viewed =
                    CheckedOutPull { branch, repository: repository.clone(), directory: place.inner().clone() };
                let origin = Origin { checkout: place, repository };
                Pushing::Describing(Describing { viewed, pushes, respelled, origin })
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

    fn next(self, viewed: <Self::Asks as Request>::Answer) -> Pushing<K> {
        let Describing { pushes, respelled, origin, .. } = self;
        match viewed.ignoring(Ignored::Unrespelled) {
            Some(described) => {
                let ahead = Compare::Ahead {
                    head: described.head(),
                    repository: origin.repository.clone(),
                    directory: origin.checkout.inner().clone(),
                };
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

    fn next(self, compared: <Self::Asks as Request>::Answer) -> Pushing<K> {
        let Respelling { pushes, respelled, origin, described, .. } = self;
        let cites = compared.ignoring(Ignored::Unrespelled).map(Compared::cites);
        let citing = cites.filter(|cited| cited.details().next().is_some());
        match citing.map(|cited| PullBody::generated(&cited)).filter(|generated| generated != described.body()) {
            Some(generated) => {
                let edit = BodyEdit {
                    pull: described.number(),
                    body: generated.inner().clone(),
                    repository: origin.repository.clone(),
                    directory: origin.checkout.inner().clone(),
                };
                Pushing::Spelling(Spelling { edit, pushes, respelled })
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

    fn next(self, _edited: <Self::Asks as Request>::Answer) -> Pushing<K> {
        let Spelling { edit, pushes, respelled } = self;
        pushes.take(Respelled(respelled.0.into_iter().chain([edit.pull]).collect()))
    }
}
