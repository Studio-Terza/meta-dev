mod boundary;

use claude_ports::{Long, Prompt, Reply, Unreplied};
use design_messages::{Quote, Said};
use dispatch_ports::Unanswered;
use invariants::Ignoring;
use machine::{Driven, Edge, Fanned, Next, steps};
use transcript_ports::Body;

use super::answers::{Answers, Asked, Moment, Reading, Unread};
use crate::cli::request::Place;
use crate::cli::request::ignored::Ignored;
pub use boundary::{Census, Planted, Tree};

#[derive(Next, Debug)]
pub enum Sought<K: Edge<Answers>>
where
    K::Next: Driven,
{
    Searching(Searching<K>),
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

#[derive(Next, Debug)]
pub enum Growing<K: Edge<Planted>>
where
    K::Next: Driven,
{
    Attaching(Attaching<K>),
    Grown(K::Next),
}

#[derive(Debug)]
pub struct Grove;

#[steps]
impl Grove {
    pub fn planted<K>(history: &[Said], scratch: &Place, then: K) -> Building<K>
    where
        K: Edge<Planted>,
        K::Next: Driven,
    {
        Building { building: Tree::building(history, scratch), history: history.to_vec(), then }
    }

    #[asks(building: Long)]
    pub fn building<K: Edge<Planted>>(history: &[Said], then: K, built: Result<Reply, Unanswered<Unreplied>>) -> K::Next
    where
        K::Next: Driven,
    {
        then.take(Planted::of(Tree::default(), built, history))
    }

    pub fn attached<K>(tree: Tree, messages: &[Said], scratch: &Place, then: K) -> Growing<K>
    where
        K: Edge<Planted>,
        K::Next: Driven,
    {
        match messages.first() {
            Some(_first) => {
                let attaching = tree.attaching(messages, scratch);
                Growing::Attaching(Attaching { attaching, tree, messages: messages.to_vec(), then })
            }
            None => Growing::Grown(then.take(Planted::kept(tree))),
        }
    }

    #[asks(attaching: Prompt)]
    pub fn attaching<K: Edge<Planted>>(
        tree: Tree,
        messages: &[Said],
        then: K,
        attached: Result<Reply, Unanswered<Unreplied>>,
    ) -> K::Next
    where
        K::Next: Driven,
    {
        then.take(Planted::of(tree, attached, messages))
    }

    pub fn searched<K>(
        scratch: &Place,
        said: &Body,
        moment: Moment,
        tree: &Tree,
        history: &[Said],
        then: K,
    ) -> Sought<K>
    where
        K: Edge<Answers>,
        K::Next: Driven,
    {
        match tree.planted() {
            Some(_root) => {
                let searching = tree.searching(said, moment, scratch);
                let (asked, place, among) = (Asked::new(said, moment), scratch.clone(), history.to_vec());
                Sought::Searching(Searching {
                    searching,
                    tree: tree.clone(),
                    history: among,
                    asked,
                    scratch: place,
                    then,
                })
            }
            None => Sought::Found(then.take(Answers::none())),
        }
    }

    #[asks(searching: Prompt)]
    pub fn searching<K: Edge<Answers>>(
        tree: &Tree,
        history: &[Said],
        asked: &Asked,
        scratch: &Place,
        then: K,
        searched: Result<Reply, Unanswered<Unreplied>>,
    ) -> Quoted<K>
    where
        K::Next: Driven,
    {
        let picked = searched.as_ref().ignoring(Ignored::Unreplied).and_then(|reply| tree.picked(reply, history));
        let unread = Unread::none().counted(searched, picked.as_ref());
        let reading = asked.reading(&picked.unwrap_or_default(), scratch);
        match reading.prompts().first() {
            Some(_first) => {
                let fanned = Fanned(reading.prompts().to_vec());
                Quoted::Quoting(Quoting { fanned, reading, unread, then })
            }
            None => Quoted::Found(then.take(Answers::found(Vec::new(), unread))),
        }
    }

    #[asks(fanned: Fanned<Prompt>)]
    pub fn quoting<K: Edge<Answers>>(
        reading: &Reading,
        unread: Unread,
        then: K,
        fanned: Vec<Result<Reply, Unanswered<Unreplied>>>,
    ) -> K::Next
    where
        K::Next: Driven,
    {
        let replies: Vec<Option<Reply>> =
            fanned.iter().map(|reply| reply.as_ref().ignoring(Ignored::Unreplied).cloned()).collect();
        let read = reading.quoted(&replies);
        let counted = unread.plus(Unread::of(fanned, &read));
        let quoted: Vec<Quote> = read.into_iter().flatten().flatten().collect();
        then.take(Answers::found(quoted, counted))
    }
}
