mod boundary;

use std::ops::Not;

use claude_ports::{Long, Prompt};
use design_messages::Said;
use file_ports::Text;
use invariants::Ignoring;
use json_ports::Json;
use machine::{Both, Boxed, Driven, Edge, Fanned, Request, State, Write, Written};
use machine_derive::{Asking, Next};
use pipeline::Measure;
use transcript_ports::Body;

use super::answers::{Answers, Asked, Picked, Picking, Reading, Search, Shelf, Unread};
use crate::cli::request::Place;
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
    Quoting(Quoting<K>),
    Found(K::Next),
}

#[derive(Debug)]
pub struct Grove<K> {
    pub rest: Vec<Vec<Said>>,
    pub scratch: Place,
    pub then: K,
}

#[derive(Debug)]
pub struct Seen {
    tree: Tree,
    history: Vec<Said>,
    fresh: Vec<Said>,
    asked: Asked,
    scratch: Place,
    file: Place,
}

#[derive(Debug)]
pub struct Looking<'asked, K> {
    pub scratch: &'asked Place,
    pub said: &'asked Body,
    pub history: &'asked [Said],
    pub file: &'asked Place,
    pub then: K,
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
    shelves: Vec<Shelf>,
    then: K,
}

impl<K: Edge<Planted>> Edge<Planted> for Grove<K>
where
    K::Next: Driven,
{
    type Next = Grown<K>;

    fn take(self, planted: Planted) -> Grown<K> {
        let Grove { rest, scratch, then } = self;
        match rest.split_first() {
            Some((slice, later)) => {
                let planting = planted.building(slice, &scratch);
                let grove = Grove { rest: later.to_vec(), scratch, then };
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

impl<K: Edge<Answers>> Edge<Option<Tree>> for Looking<'_, K>
where
    K::Next: Driven,
{
    type Next = Looked<K>;

    fn take(self, tree: Option<Tree>) -> Looked<K> {
        let Looking { scratch, said, history, file, then } = self;
        match tree.filter(|planted| planted.planted().is_some()) {
            Some(planted) => {
                let fresh = planted.since(history);
                let attaching = fresh.first().map(|_first| planted.attaching(&fresh, scratch));
                let searching = planted.searching(said, scratch);
                let seen = Seen {
                    tree: planted,
                    history: history.to_vec(),
                    fresh,
                    asked: Asked::new(said),
                    scratch: scratch.clone(),
                    file: file.clone(),
                };
                Looked::Seeking(Boxed::new(Seeking { searching, attaching, seen, then }))
            }
            None => match Asked::new(said).reading(history, scratch).take(then) {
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

    fn next(self, Both(searched, attached): <Self::Asks as Request>::Answer) -> Quoted<K> {
        let Seeking { seen, then, .. } = self;
        let Seen { tree, history, fresh, asked, scratch, file } = &seen;
        let unread = Unread::heard(&searched).joined(attached.as_ref().map_or_default(Unread::heard));
        let picked = searched.ignoring(Ignored::Unreplied).map(|listed| tree.picked(listed, history));
        let grown = attached
            .and_then(|reply| reply.ignoring(Ignored::Unreplied))
            .map(|listed| tree.clone().grown(listed, fresh));
        let Picks { said, shelves } = picked.unwrap_or_else(Picks::none);
        let reading = asked.reading(&Tree::among(said, fresh), scratch);
        let json = grown.and_then(|kept| Json::Compact.written(&kept).ignoring(Ignored::Ungrafted));
        let write = json.map(|written| Write(file.file(), Text::new(written)));
        match reading.prompts().first() {
            Some(_first) => {
                let fanned = Fanned(reading.prompts().to_vec());
                Quoted::Quoting(Quoting { fanned, write, reading, unread, shelves, then })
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

    fn next(self, Both(fanned, written): <Self::Asks as Request>::Answer) -> K::Next {
        let Quoting { reading, unread, shelves, then, .. } = self;
        let _kept: Option<Written> = written.and_then(|wrote| wrote.ignoring(Ignored::Ungrafted));
        then.take(reading.quoted(fanned).shelved(shelves, unread))
    }
}
