mod boundary;

use std::ops::Not;

use claude_ports::{Listed, Long, Prompt, Unreplied};
use design_messages::Said;
use dispatch_ports::Unanswered;
use file_ports::Text;
use invariants::Ignoring;
use json_ports::Json;
use machine::{Boxed, Driven, Edge, Fanned, Refusal, Write, Written};
use machine_derive::{Next, State};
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
pub struct Grove;

#[derive(Debug)]
pub struct Seen {
    tree: Tree,
    history: Vec<Said>,
    fresh: Vec<Said>,
    asked: Asked,
    scratch: Place,
    file: Place,
}

#[derive(Clone, Copy, Debug)]
pub struct Looking<'asked> {
    pub scratch: &'asked Place,
    pub said: &'asked Body,
    pub history: &'asked [Said],
    pub file: &'asked Place,
}

#[derive(State, Debug)]
#[state(Next = Grown<K>, by = Grove::building)]
pub struct Building<K: Edge<Planted>>
where
    K::Next: Driven,
{
    #[asks]
    planting: Long<Ruling>,
    planted: Planted,
    slice: Vec<Said>,
    rest: Vec<Vec<Said>>,
    scratch: Place,
    then: K,
}

#[derive(Next, Debug)]
pub enum Grown<K: Edge<Planted>>
where
    K::Next: Driven,
{
    Planted(K::Next),
    Building(Boxed<Building<K>>),
}

#[derive(State, Debug)]
#[state(Next = Quoted<K>, by = Grove::seeking)]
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

#[derive(State, Debug)]
#[state(Next = K::Next, by = Grove::quoting)]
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

impl Grove {
    pub fn planted<K>(history: &[Said], scratch: &Place, then: K) -> Building<K>
    where
        K: Edge<Planted>,
        K::Next: Driven,
    {
        let planted = Planted::seeded();
        Building {
            planting: planted.building(history, scratch),
            planted,
            slice: history.to_vec(),
            rest: Vec::new(),
            scratch: scratch.clone(),
            then,
        }
    }

    fn grown<K>(planted: Planted, rest: &[Vec<Said>], scratch: &Place, then: K) -> Grown<K>
    where
        K: Edge<Planted>,
        K::Next: Driven,
    {
        match rest.split_first() {
            Some((slice, later)) => Grown::Building(Boxed::new(Building {
                planting: planted.building(slice, scratch),
                planted,
                slice: slice.clone(),
                rest: later.to_vec(),
                scratch: scratch.clone(),
                then,
            })),
            None => Grown::Planted(then.take(planted)),
        }
    }

    pub fn building<K: Edge<Planted>>(
        state: Building<K>,
        built: Result<Listed<Ruling>, Unanswered<Unreplied>>,
    ) -> Grown<K>
    where
        K::Next: Driven,
    {
        let Building { planted, slice, rest, scratch, then, .. } = state;
        let halves = slice.split_at_checked(slice.len() / 2).filter(|(front, _back)| front.is_empty().not());
        match (&built, halves) {
            (Err(_unread), Some((front, back))) => {
                let slices: Vec<Vec<Said>> = [front.to_vec(), back.to_vec()].into_iter().chain(rest).collect();
                Grove::grown(planted, &slices, &scratch, then)
            }
            (Ok(_), _) | (Err(_), None) => Grove::grown(planted.kept(built, &slice), &rest, &scratch, then),
        }
    }

    pub fn looked<K>(asked: Looking<'_>, tree: Option<Tree>, then: K) -> Looked<K>
    where
        K: Edge<Answers>,
        K::Next: Driven,
    {
        let Looking { scratch, said, history, file } = asked;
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
            None => match Answers::searched(scratch, said, history, then) {
                Search::Picking(picking) => Looked::Picking(picking),
                Search::Found(next) => Looked::Found(next),
            },
        }
    }

    pub fn seeking<K: Edge<Answers>>(
        state: Seeking<K>,
        searched: Result<Listed<NodeId>, Unanswered<Unreplied>>,
        attached: Option<Result<Listed<Ruling>, Unanswered<Unreplied>>>,
    ) -> Quoted<K>
    where
        K::Next: Driven,
    {
        let Seeking { seen, then, .. } = state;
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

    pub fn quoting<K: Edge<Answers>>(
        state: Quoting<K>,
        fanned: Vec<Result<Listed<Picked>, Unanswered<Unreplied>>>,
        written: Option<Result<Written, Refusal>>,
    ) -> K::Next
    where
        K::Next: Driven,
    {
        let Quoting { reading, unread, shelves, then, .. } = state;
        let _kept: Option<Written> = written.and_then(|wrote| wrote.ignoring(Ignored::Ungrafted));
        then.take(reading.quoted(fanned).shelved(shelves, unread))
    }
}
