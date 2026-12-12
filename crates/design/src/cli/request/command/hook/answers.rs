mod boundary;

use claude_ports::{Prompt, Reply, Unreplied};
use design_messages::{Quote, Said};
use dispatch_ports::Unanswered;
use invariants::Ignoring;
use machine::{Driven, Edge, Fanned};
use machine_derive::{Next, State};
use transcript_ports::Body;

use crate::cli::request::Place;
use crate::cli::request::ignored::Ignored;
pub(crate) use boundary::Moment;
pub use boundary::{Answers, Asked, Heading, Parts, Reading, Replied, Shelf, Unread};

#[derive(Next, Debug)]
pub enum Search<K: Edge<Answers>>
where
    K::Next: Driven,
{
    Picking(Picking<K>),
    Found(K::Next),
}

#[derive(State, Debug)]
#[state(Next = K::Next, by = Answers::picking)]
pub struct Picking<K: Edge<Answers>>
where
    K::Next: Driven,
{
    #[asks]
    fanned: Fanned<Prompt>,
    reading: Reading,
    then: K,
}

impl Answers {
    pub fn searched<K>(scratch: &Place, said: &Body, moment: Moment, history: &[Said], then: K) -> Search<K>
    where
        K: Edge<Answers>,
        K::Next: Driven,
    {
        let reading = Asked::new(said, moment).reading(history, scratch);
        match reading.prompts().first() {
            Some(_first) => Search::Picking(Picking { fanned: Fanned(reading.prompts().to_vec()), reading, then }),
            None => Search::Found(then.take(Answers::none())),
        }
    }

    pub fn picking<K: Edge<Answers>>(state: Picking<K>, fanned: Vec<Result<Reply, Unanswered<Unreplied>>>) -> K::Next
    where
        K::Next: Driven,
    {
        let Picking { reading, then, .. } = state;
        let replies: Vec<Option<Reply>> =
            fanned.iter().map(|reply| reply.as_ref().ignoring(Ignored::Unreplied).cloned()).collect();
        let read = reading.quoted(&replies);
        let unread = Unread::of(fanned, &read);
        let quoted: Vec<Quote> = read.into_iter().flatten().flatten().collect();
        then.take(Answers::found(quoted, unread))
    }
}
