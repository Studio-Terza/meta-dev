use std::fmt;

use design_messages::AgentId;
use dispatch_ports::{Ran, Unanswered};
use gh_ports::{
    BodyEdit, BranchUpdate, CheckedOutPull, Compare, Compared, Described, LabelEdit, Open, OpenPulls, PullNumber,
};
use invariants::Ignoring;
use json_ports::JsonFailure;
use machine::{Driven, Edge, Next, State};
use newtype::Wrapping;

use super::super::cites::Cites;
use crate::cli::request::Place;
use crate::cli::request::ignored::Ignored;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Followed {
    Updated(PullNumber),
    Behind(PullNumber),
}

#[derive(Debug)]
pub struct Owned {
    followed: Followed,
    agent: Option<AgentId>,
}

#[derive(Debug)]
pub struct Respelled(pub Vec<PullNumber>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Labelled {
    Removed,
    Added,
}

#[derive(Debug)]
pub struct Pushes<K> {
    places: Vec<Place>,
    respelled: Vec<PullNumber>,
    then: K,
}

#[derive(Debug)]
pub struct Opens<K> {
    place: Place,
    open: Vec<Open>,
    followed: Vec<Followed>,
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

#[derive(State, Debug)]
#[state(to = Pushing<K>, by = Describing::described)]
pub struct Describing<K: Edge<Respelled>>
where
    K::Next: Driven,
{
    #[asks]
    viewed: CheckedOutPull,
    pushes: Pushes<K>,
    place: Place,
}

#[derive(State, Debug)]
#[state(to = Pushing<K>, by = Respelling::compared)]
pub struct Respelling<K: Edge<Respelled>>
where
    K::Next: Driven,
{
    #[asks]
    ahead: Compare,
    pushes: Pushes<K>,
    place: Place,
    described: Described,
}

#[derive(State, Debug)]
#[state(to = Pushing<K>, by = Spelling::spelled)]
pub struct Spelling<K: Edge<Respelled>>
where
    K::Next: Driven,
{
    #[asks]
    edit: BodyEdit,
    pushes: Pushes<K>,
}

#[derive(Next, Debug)]
pub enum Following<K: Edge<Vec<Followed>>>
where
    K::Next: Driven,
{
    Done(K::Next),
    Comparing(Comparing<K>),
    Updating(Updating<K>),
    Unlabelling(Unlabelling<K>),
}

#[derive(State, Debug)]
#[state(to = Following<K>, by = Listing::listed)]
pub struct Listing<K: Edge<Vec<Followed>>>
where
    K::Next: Driven,
{
    #[asks]
    pulls: OpenPulls,
    opens: Opens<K>,
}

#[derive(State, Debug)]
#[state(to = Following<K>, by = Comparing::compared)]
pub struct Comparing<K: Edge<Vec<Followed>>>
where
    K::Next: Driven,
{
    #[asks]
    behind: Compare,
    opens: Opens<K>,
    pull: PullNumber,
}

#[derive(State, Debug)]
#[state(to = Following<K>, by = Updating::updated)]
pub struct Updating<K: Edge<Vec<Followed>>>
where
    K::Next: Driven,
{
    #[asks]
    update: BranchUpdate,
    opens: Opens<K>,
    pull: PullNumber,
}

#[derive(State, Debug)]
#[state(to = Relabelling<K>, by = Unlabelling::unlabelled)]
pub struct Unlabelling<K: Edge<Vec<Followed>>>
where
    K::Next: Driven,
{
    #[asks]
    edit: LabelEdit,
    opens: Opens<K>,
    pull: PullNumber,
}

#[derive(State, Debug)]
#[state(to = Following<K>, by = Relabelling::relabelled)]
pub struct Relabelling<K: Edge<Vec<Followed>>>
where
    K::Next: Driven,
{
    #[asks]
    edit: LabelEdit,
    opens: Opens<K>,
    pull: PullNumber,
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

impl<K: Edge<Respelled>> Describing<K>
where
    K::Next: Driven,
{
    fn described(self, viewed: Result<Described, Unanswered<JsonFailure>>) -> Pushing<K> {
        let Describing { pushes, place, .. } = self;
        match viewed.ignoring(Ignored::Unrespelled) {
            Some(described) => {
                let ahead = Compare::Ahead { head: described.head(), directory: place.inner().clone() };
                Pushing::Respelling(Respelling { ahead, pushes, place, described })
            }
            None => pushes.next(),
        }
    }
}

impl<K: Edge<Respelled>> Respelling<K>
where
    K::Next: Driven,
{
    fn compared(self, compared: Result<Compared, Unanswered<JsonFailure>>) -> Pushing<K> {
        let Respelling { pushes, place, described, .. } = self;
        let read = compared.ignoring(Ignored::Unrespelled);
        let body = read.and_then(|ahead| Cites::read(&ahead.messages()).respelled(described.body()));
        match body {
            Some(respelled) => {
                let directory = place.inner().clone();
                let edit = BodyEdit { pull: described.number(), body: respelled.into_inner(), directory };
                Pushing::Spelling(Spelling { edit, pushes })
            }
            None => pushes.next(),
        }
    }
}

impl<K: Edge<Respelled>> Spelling<K>
where
    K::Next: Driven,
{
    fn spelled(self, _edited: Option<Ran>) -> Pushing<K> {
        let Spelling { edit, pushes } = self;
        let respelled = pushes.respelled.iter().copied().chain([edit.pull]).collect();
        Pushes { respelled, ..pushes }.next()
    }
}

impl<K: Edge<Vec<Followed>>> Opens<K>
where
    K::Next: Driven,
{
    const GATE: &'static str = "mutants";

    pub fn begun(place: Place, then: K) -> Listing<K> {
        let pulls = OpenPulls { directory: place.inner().clone() };
        Listing { pulls, opens: Opens { place, open: Vec::new(), followed: Vec::new(), then } }
    }

    fn next(self) -> Following<K> {
        let Opens { place, open, followed, then } = self;
        match open.split_first() {
            Some((first, rest)) => {
                let behind = Compare::Behind { head: first.head(), directory: place.inner().clone() };
                let opens = Opens { place, open: rest.to_vec(), followed, then };
                Following::Comparing(Comparing { behind, opens, pull: first.number() })
            }
            None => Following::Done(then.take(followed)),
        }
    }

    fn with(self, followed: Followed) -> Following<K> {
        let all = self.followed.iter().copied().chain([followed]).collect();
        Opens { followed: all, ..self }.next()
    }

    fn label(&self, pull: PullNumber, edit: Labelled) -> LabelEdit {
        let (label, directory) = (String::from(Self::GATE), self.place.inner().clone());
        match edit {
            Labelled::Removed => LabelEdit::Removed { pull, label, directory },
            Labelled::Added => LabelEdit::Added { pull, label, directory },
        }
    }
}

impl<K: Edge<Vec<Followed>>> Listing<K>
where
    K::Next: Driven,
{
    fn listed(self, listed: Result<Vec<Open>, Unanswered<JsonFailure>>) -> Following<K> {
        let open = listed.ignoring(Ignored::Unfollowed).unwrap_or_default();
        Opens { open, ..self.opens }.next()
    }
}

impl<K: Edge<Vec<Followed>>> Comparing<K>
where
    K::Next: Driven,
{
    fn compared(self, compared: Result<Compared, Unanswered<JsonFailure>>) -> Following<K> {
        let Comparing { opens, pull, .. } = self;
        match compared.ignoring(Ignored::Uncompared).and_then(Compared::behind) {
            Some(_lacking) => {
                let update = BranchUpdate { pull, directory: opens.place.inner().clone() };
                Following::Updating(Updating { update, opens, pull })
            }
            None => opens.next(),
        }
    }
}

impl<K: Edge<Vec<Followed>>> Updating<K>
where
    K::Next: Driven,
{
    fn updated(self, ran: Option<Ran>) -> Following<K> {
        let Updating { opens, pull, .. } = self;
        match ran.and_then(Ran::printed) {
            Some(_updated) => {
                Following::Unlabelling(Unlabelling { edit: opens.label(pull, Labelled::Removed), opens, pull })
            }
            None => opens.with(Followed::Behind(pull)),
        }
    }
}

impl<K: Edge<Vec<Followed>>> Unlabelling<K>
where
    K::Next: Driven,
{
    fn unlabelled(self, _unlabelled: Option<Ran>) -> Relabelling<K> {
        let Unlabelling { opens, pull, .. } = self;
        Relabelling { edit: opens.label(pull, Labelled::Added), opens, pull }
    }
}

impl<K: Edge<Vec<Followed>>> Relabelling<K>
where
    K::Next: Driven,
{
    fn relabelled(self, _labelled: Option<Ran>) -> Following<K> {
        let Relabelling { opens, pull, .. } = self;
        opens.with(Followed::Updated(pull))
    }
}

impl Followed {
    pub fn pull(self) -> PullNumber {
        match self {
            Followed::Updated(pull) | Followed::Behind(pull) => pull,
        }
    }

    pub fn owned(self, agent: Option<AgentId>) -> Owned {
        Owned { followed: self, agent }
    }
}

impl fmt::Display for Owned {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.followed {
            Followed::Updated(pull) => write!(formatter, "Updated #{pull}"),
            Followed::Behind(pull) => write!(formatter, "Behind #{pull}"),
        }?;
        self.agent.as_ref().map_or(Ok(()), |agent| write!(formatter, " → {agent}"))
    }
}
