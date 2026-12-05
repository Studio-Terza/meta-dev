use std::convert::Infallible;

use dispatch_ports::{Ran, Unanswered};
use gh_ports::{BodyEdit, CheckedOutPull, Compare, Compared, Described, PullNumber, Repository};
use git_ports::{Branch, CurrentBranch, OriginRemote, Remote, Unbranched};
use invariants::Ignoring;
use json_ports::JsonFailure;
use machine::{Driven, Edge, Next, steps};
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

#[steps]
impl Respelled {
    #[asks(branch: CurrentBranch, remote: OriginRemote)]
    pub fn locating<K: Edge<Respelled>>(
        pushes: Pushes<K>,
        place: Place,
        current: Result<Branch, Unanswered<Unbranched>>,
        remote: Result<Remote, Unanswered<Infallible>>,
    ) -> Pushing<K>
    where
        K::Next: Driven,
    {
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

    #[asks(viewed: CheckedOutPull)]
    pub fn describing<K: Edge<Respelled>>(
        pushes: Pushes<K>,
        origin: Origin,
        viewed: Result<Described, Unanswered<JsonFailure>>,
    ) -> Pushing<K>
    where
        K::Next: Driven,
    {
        match viewed.ignoring(Ignored::Unrespelled) {
            Some(described) => {
                let ahead = Compare::Ahead {
                    head: described.head(),
                    repository: origin.repository.clone(),
                    directory: origin.checkout.inner().clone(),
                };
                Pushing::Respelling(Respelling { ahead, pushes, origin, described })
            }
            None => pushes.next(),
        }
    }

    #[asks(ahead: Compare)]
    pub fn respelling<K: Edge<Respelled>>(
        pushes: Pushes<K>,
        origin: &Origin,
        described: &Described,
        compared: Result<Compared, Unanswered<JsonFailure>>,
    ) -> Pushing<K>
    where
        K::Next: Driven,
    {
        let read = compared.ignoring(Ignored::Unrespelled);
        match read.and_then(|ahead| Cites::read(&ahead.messages()).respelled(described.body())) {
            Some(respelled) => {
                let edit = BodyEdit {
                    pull: described.number(),
                    body: respelled.into_inner(),
                    repository: origin.repository.clone(),
                    directory: origin.checkout.inner().clone(),
                };
                Pushing::Spelling(Spelling { edit, pushes })
            }
            None => pushes.next(),
        }
    }

    #[asks(edit: BodyEdit)]
    pub fn spelling<K: Edge<Respelled>>(edit: &BodyEdit, pushes: Pushes<K>, _edited: Option<Ran>) -> Pushing<K>
    where
        K::Next: Driven,
    {
        let respelled = pushes.respelled.iter().copied().chain([edit.pull]).collect();
        Pushes { respelled, ..pushes }.next()
    }
}
