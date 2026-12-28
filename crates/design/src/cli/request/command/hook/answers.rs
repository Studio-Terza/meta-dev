mod boundary;

use claude_ports::{Listed, Prompt, Unreplied};
use design_messages::Said;
use dispatch_ports::Unanswered;
use machine::{Driven, Edge, Fanned};
use machine_derive::{Next, State};
use transcript_ports::Body;

use crate::cli::request::Place;
pub use boundary::{Answers, Asked, Heading, Parts, Picked, Reading, Shelf, Unread};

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
    fanned: Fanned<Prompt<Picked>>,
    reading: Reading,
    then: K,
}

impl Answers {
    pub fn searched<K>(scratch: &Place, said: &Body, history: &[Said], then: K) -> Search<K>
    where
        K: Edge<Answers>,
        K::Next: Driven,
    {
        let reading = Asked::new(said).reading(history, scratch);
        match reading.prompts().first() {
            Some(_first) => Search::Picking(Picking { fanned: Fanned(reading.prompts().to_vec()), reading, then }),
            None => Search::Found(then.take(Answers::none())),
        }
    }

    pub fn picking<K: Edge<Answers>>(
        Picking { reading, then, .. }: Picking<K>,
        fanned: Vec<Result<Listed<Picked>, Unanswered<Unreplied>>>,
    ) -> K::Next
    where
        K::Next: Driven,
    {
        then.take(reading.quoted(fanned))
    }
}
