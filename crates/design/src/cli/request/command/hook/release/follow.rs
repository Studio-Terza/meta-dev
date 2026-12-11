use std::convert::Infallible;

use dispatch_ports::{Ran, Unanswered};
use gh_ports::{BodyEdit, CheckedOutPull, Compare, Compared, Described, PullNumber, Repository};
use git_ports::{Branch, CurrentBranch, OriginRemote, Remote, Unbranched};
use invariants::Ignoring;
use json_ports::JsonFailure;
use machine::{Driven, Edge, Next, State};
use newtype::Wrapping;

use super::super::cites::Cites;
use crate::cli::request::ignored::Ignored;
use crate::cli::request::{Origin, Place};

#[derive(Debug)]
pub struct Respelled(pub Vec<PullNumber>);

#[derive(Debug)]
pub struct Pushes<K> {
    places: Vec<Place>,
    respelled: Vec<PullNumber>,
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

impl<K: Edge<Respelled>> Pushes<K>
where
    K::Next: Driven,
{
    pub fn begun(places: Vec<Place>, then: K) -> Pushing<K> {
        Pushes { places, respelled: Vec::new(), then }.next()
    }

    fn next(self) -> Pushing<K> {
        let Pushes { places, respelled, then } = self;
        match places.split_first() {
            Some((place, rest)) => {
                let branch = CurrentBranch { directory: place.inner().clone() };
                let remote = OriginRemote { directory: place.inner().clone() };
                let pushes = Pushes { places: rest.to_vec(), respelled, then };
                Pushing::Locating(Locating { branch, remote, pushes, place: place.clone() })
            }
            None => Pushing::Done(then.take(Respelled(respelled))),
        }
    }
}

#[derive(State, Debug)]
#[state(Next = Pushing<K>, by = Respelled::locating)]
pub struct Locating<K: Edge<Respelled>>
where
    K::Next: Driven,
{
    #[asks]
    branch: CurrentBranch,
    #[asks]
    remote: OriginRemote,
    pushes: Pushes<K>,
    place: Place,
}

#[derive(State, Debug)]
#[state(Next = Pushing<K>, by = Respelled::describing)]
pub struct Describing<K: Edge<Respelled>>
where
    K::Next: Driven,
{
    #[asks]
    viewed: CheckedOutPull,
    pushes: Pushes<K>,
    origin: Origin,
}

#[derive(State, Debug)]
#[state(Next = Pushing<K>, by = Respelled::respelling)]
pub struct Respelling<K: Edge<Respelled>>
where
    K::Next: Driven,
{
    #[asks]
    ahead: Compare,
    pushes: Pushes<K>,
    origin: Origin,
    described: Described,
}

#[derive(State, Debug)]
#[state(Next = Pushing<K>, by = Respelled::spelling)]
pub struct Spelling<K: Edge<Respelled>>
where
    K::Next: Driven,
{
    #[asks]
    edit: BodyEdit,
    pushes: Pushes<K>,
}

impl Respelled {
    pub fn locating<K: Edge<Respelled>>(
        state: Locating<K>,
        current: Result<Branch, Unanswered<Unbranched>>,
        remote: Result<Remote, Unanswered<Infallible>>,
    ) -> Pushing<K>
    where
        K::Next: Driven,
    {
        let Locating { pushes, place, .. } = state;
        let owned = remote.ignoring(Ignored::Unrespelled).and_then(|read| Repository::remote(read.url()));
        match (current.ignoring(Ignored::Unrespelled), owned) {
            (Some(branch), Some(repository)) => {
                let viewed =
                    CheckedOutPull { branch, repository: repository.clone(), directory: place.inner().clone() };
                let origin = Origin { checkout: place, repository };
                Pushing::Describing(Describing { viewed, pushes, origin })
            }
            (None, _) | (_, None) => pushes.next(),
        }
    }

    pub fn describing<K: Edge<Respelled>>(
        state: Describing<K>,
        viewed: Result<Described, Unanswered<JsonFailure>>,
    ) -> Pushing<K>
    where
        K::Next: Driven,
    {
        let Describing { pushes, origin, .. } = state;
        match viewed.ignoring(Ignored::Unrespelled) {
            Some(described) => {
                let ahead = described.made(|_number, head, _body| Compare::Ahead {
                    head,
                    repository: origin.repository.clone(),
                    directory: origin.checkout.inner().clone(),
                });
                Pushing::Respelling(Respelling { ahead, pushes, origin, described })
            }
            None => pushes.next(),
        }
    }

    pub fn respelling<K: Edge<Respelled>>(
        state: Respelling<K>,
        compared: Result<Compared, Unanswered<JsonFailure>>,
    ) -> Pushing<K>
    where
        K::Next: Driven,
    {
        let Respelling { pushes, origin, described, .. } = state;
        let read = compared.ignoring(Ignored::Unrespelled);
        let edit = described.made(|number, _head, body| {
            let respelled = read.and_then(|ahead| Cites::read(&ahead.messages()).respelled(body))?;
            Some(BodyEdit {
                pull: number,
                body: respelled.inner().clone(),
                repository: origin.repository.clone(),
                directory: origin.checkout.inner().clone(),
            })
        });
        match edit {
            Some(spelled) => Pushing::Spelling(Spelling { edit: spelled, pushes }),
            None => pushes.next(),
        }
    }

    pub fn spelling<K: Edge<Respelled>>(state: Spelling<K>, _edited: Option<Ran>) -> Pushing<K>
    where
        K::Next: Driven,
    {
        let Spelling { edit, pushes } = state;
        let respelled = pushes.respelled.iter().copied().chain([edit.pull]).collect();
        Pushes { respelled, ..pushes }.next()
    }
}
