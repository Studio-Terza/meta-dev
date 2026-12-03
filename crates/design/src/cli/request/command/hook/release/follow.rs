use dispatch_ports::{Ran, Unanswered};
use gh_ports::{BodyEdit, CheckedOutPull, Compare, Compared, Described, PullNumber};
use invariants::Ignoring;
use json_ports::JsonFailure;
use machine::{Driven, Edge, Next, steps};
use newtype::Wrapping;

use super::super::cites::Cites;
use crate::cli::request::Place;
use crate::cli::request::ignored::Ignored;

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
                let viewed = CheckedOutPull { directory: place.inner().clone() };
                let pushes = Pushes { places: rest.to_vec(), respelled, then };
                Pushing::Describing(Describing { viewed, pushes, place: place.clone() })
            }
            None => Pushing::Done(then.take(Respelled(respelled))),
        }
    }
}

#[steps]
impl Respelled {
    #[asks(viewed: CheckedOutPull)]
    pub fn describing<K: Edge<Respelled>>(
        pushes: Pushes<K>,
        place: Place,
        viewed: Result<Described, Unanswered<JsonFailure>>,
    ) -> Pushing<K>
    where
        K::Next: Driven,
    {
        match viewed.ignoring(Ignored::Unrespelled) {
            Some(described) => {
                let ahead = Compare::Ahead { head: described.head(), directory: place.inner().clone() };
                Pushing::Respelling(Respelling { ahead, pushes, place, described })
            }
            None => pushes.next(),
        }
    }

    #[asks(ahead: Compare)]
    pub fn respelling<K: Edge<Respelled>>(
        pushes: Pushes<K>,
        place: &Place,
        described: &Described,
        compared: Result<Compared, Unanswered<JsonFailure>>,
    ) -> Pushing<K>
    where
        K::Next: Driven,
    {
        let read = compared.ignoring(Ignored::Unrespelled);
        match read.and_then(|ahead| Cites::read(&ahead.messages()).respelled(described.body())) {
            Some(respelled) => {
                let directory = place.inner().clone();
                let edit = BodyEdit { pull: described.number(), body: respelled.into_inner(), directory };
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
