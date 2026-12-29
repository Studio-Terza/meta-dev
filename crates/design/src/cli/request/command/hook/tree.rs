mod boundary;

use std::ops::Not;

use claude_ports::{Long, Prompt};
use design_messages::Said;
use invariants::Ignoring;
use machine::{Boxed, Driven, Edge, Fanned, Request, State, Write, Written};
use machine_derive::{Asking, Next};
use pipeline::Measure;
use transcript_ports::Body;

use super::answers::{Answers, Asked, Picked, Picking, Reading, Search, Unread};
use super::plot::Plot;
use crate::cli::request::ignored::Ignored;
pub use boundary::{Census, Planted, Ruling, Tree};
use boundary::{NodeId, Picks};

#[derive(Next, Debug)]
pub enum Looked<K: Edge<Answers>>
where
    K::Next: Driven,
{
    Seeking(Boxed<Seeking<K>>),
    Picking(Picking<K>),
    Found(K::Next),
}

#[derive(Next, Debug)]
pub enum Quoted<K: Edge<Answers>>
where
    K::Next: Driven,
{
    Quoting(Boxed<Quoting<K>>),
    Found(K::Next),
}

#[derive(Debug)]
pub struct Grove<K> {
    rest: Vec<Vec<Said>>,
    plot: Plot,
    then: K,
}

#[derive(Debug)]
pub struct Inquiry {
    asked: Asked,
    history: Vec<Said>,
    plot: Plot,
}

#[derive(Debug)]
pub struct Seen {
    tree: Tree,
    fresh: Vec<Said>,
    inquiry: Inquiry,
}

#[derive(Asking, Debug)]
pub struct Building<K: Edge<Planted>>
where
    K::Next: Driven,
{
    #[asks]
    planting: Long<Ruling>,
    planted: Planted,
    slice: Vec<Said>,
    grove: Grove<K>,
}

#[derive(Next, Debug)]
pub enum Grown<K: Edge<Planted>>
where
    K::Next: Driven,
{
    Planted(K::Next),
    Building(Boxed<Building<K>>),
}

#[derive(Asking, Debug)]
pub struct Seeking<K: Edge<Answers>>
where
    K::Next: Driven,
{
    #[asks]
    searching: Prompt<NodeId>,
    #[asks]
    attaching: Option<Prompt<Ruling>>,
    seen: Seen,
    then: K,
}

#[derive(Asking, Debug)]
pub struct Quoting<K: Edge<Answers>>
where
    K::Next: Driven,
{
    #[asks]
    fanned: Fanned<Prompt<Picked>>,
    #[asks]
    write: Option<Write>,
    reading: Reading,
    unread: Unread,
    picks: Picks,
    then: K,
}

impl<K> Grove<K> {
    pub fn new(history: Vec<Said>, plot: Plot, then: K) -> Grove<K> {
        Grove { rest: vec![history], plot, then }
    }
}

impl<K: Edge<Planted>> Edge<Planted> for Grove<K>
where
    K::Next: Driven,
{
    type Next = Grown<K>;

    fn take(self, planted: Planted) -> Grown<K> {
        let Grove { rest, plot, then } = self;
        match rest.split_first() {
            Some((slice, later)) => {
                let planting = planted.building(slice, &plot);
                let grove = Grove { rest: later.to_vec(), plot, then };
                Grown::Building(Boxed::new(Building { planting, planted, slice: slice.clone(), grove }))
            }
            None => Grown::Planted(then.take(planted)),
        }
    }
}

impl<K: Edge<Planted>> State for Building<K>
where
    K::Next: Driven,
{
    type Next = Grown<K>;

    fn next(self, built: <Self::Asks as Request>::Answer) -> Grown<K> {
        let Building { planted, slice, grove, .. } = self;
        let halves = slice.split_at_checked(slice.len() / 2).filter(|(front, _back)| front.is_empty().not());
        match (&built, halves) {
            (Err(_unread), Some((front, back))) => {
                let rest = [front.to_vec(), back.to_vec()].into_iter().chain(grove.rest).collect();
                Grove { rest, ..grove }.take(planted)
            }
            (Ok(_), _) | (Err(_), None) => grove.take(planted.kept(built, &slice)),
        }
    }
}

impl Inquiry {
    pub fn new(said: &Body, history: Vec<Said>, plot: Plot) -> Inquiry {
        Inquiry { asked: Asked::new(said), history, plot }
    }

    pub fn looked<K: Edge<Answers>>(self, kept: Option<Tree>, then: K) -> Looked<K>
    where
        K::Next: Driven,
    {
        match kept.filter(|planted| planted.planted().is_some()) {
            Some(tree) => {
                let fresh = tree.since(&self.history);
                let attaching = fresh.first().map(|_first| tree.attaching(&fresh, &self.plot));
                let searching = tree.searching(&self.asked, &self.plot);
                let seen = Seen { tree, fresh, inquiry: self };
                Looked::Seeking(Boxed::new(Seeking { searching, attaching, seen, then }))
            }
            None => match self.asked.reading(&self.history, &self.plot).take(then) {
                Search::Picking(picking) => Looked::Picking(picking),
                Search::Found(next) => Looked::Found(next),
            },
        }
    }
}

impl<K: Edge<Answers>> State for Seeking<K>
where
    K::Next: Driven,
{
    type Next = Quoted<K>;

    fn next(
        self,
        SeekingAsks { searching: searched, attaching: attached }: <Self::Asks as Request>::Answer,
    ) -> Quoted<K> {
        let Seeking { seen, then, .. } = self;
        let Seen { tree, fresh, inquiry: Inquiry { asked, history, plot } } = &seen;
        let unread = Unread::heard(&searched).joined(attached.as_ref().map_or_default(Unread::heard));
        let picked = searched.ignoring(Ignored::Unreplied).map(|listed| tree.picked(listed, history));
        let grown = attached
            .and_then(|reply| reply.ignoring(Ignored::Unreplied))
            .map(|listed| tree.clone().grown(listed, fresh));
        let picks = picked.unwrap_or_default();
        let reading = asked.reading(&picks.among(fresh), plot);
        let write = grown.and_then(|kept| plot.written(&kept).ignoring(Ignored::Ungrafted));
        match reading.prompts().first() {
            Some(_first) => {
                let fanned = Fanned::new(reading.prompts().to_vec());
                Quoted::Quoting(Boxed::new(Quoting { fanned, write, reading, unread, picks, then }))
            }
            None => Quoted::Found(then.take(Answers::found(Vec::new(), unread))),
        }
    }
}

impl<K: Edge<Answers>> State for Quoting<K>
where
    K::Next: Driven,
{
    type Next = K::Next;

    fn next(self, QuotingAsks { fanned, write: written }: <Self::Asks as Request>::Answer) -> K::Next {
        let Quoting { reading, unread, picks, then, .. } = self;
        let _kept: Option<Written> = written.and_then(|wrote| wrote.ignoring(Ignored::Ungrafted));
        then.take(picks.shelving(reading.quoted(fanned), unread))
    }
}
