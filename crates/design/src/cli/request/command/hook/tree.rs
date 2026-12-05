mod boundary;

use claude_ports::{Long, Prompt, Reply, Unreplied};
use design_messages::Said;
use dispatch_ports::Unanswered;
use invariants::Ignoring;
use machine::{Driven, Edge, Next, steps};
use transcript_ports::Body;

use super::answers::{Answers, Moment, Unread};
use crate::cli::request::Place;
use crate::cli::request::ignored::Ignored;
pub use boundary::{Planted, Tree};

#[derive(Next, Debug)]
pub enum Sought<K: Edge<Answers>>
where
    K::Next: Driven,
{
    Searching(Searching<K>),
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
        let read = [built.ignoring(Ignored::Unreplied).and_then(|reply| Tree::default().grown(&reply, history))];
        then.take(Planted::of(read))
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
        let reply = attached.ignoring(Ignored::Unreplied);
        then.take(Planted::attached(tree, reply.as_ref(), messages))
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
                Sought::Searching(Searching { searching, tree: tree.clone(), history: history.to_vec(), then })
            }
            None => Sought::Found(then.take(Answers::none())),
        }
    }

    #[asks(searching: Prompt)]
    pub fn searching<K: Edge<Answers>>(
        tree: &Tree,
        history: &[Said],
        then: K,
        searched: Result<Reply, Unanswered<Unreplied>>,
    ) -> K::Next
    where
        K::Next: Driven,
    {
        let read = [searched.ignoring(Ignored::Unreplied).and_then(|reply| tree.ruled(&reply, history))];
        let unread = Unread::of(&read);
        let [rulings] = read;
        then.take(Answers::ruled(rulings.unwrap_or_default(), unread))
    }
}
