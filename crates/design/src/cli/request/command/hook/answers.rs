mod boundary;

use claude_ports::Prompt;
use machine::{Driven, Edge, Fanned, Request, State};
use machine_derive::{Asking, Next};

pub use boundary::{Answers, Asked, Heading, Picked, Reading, Shelf, Unread};

#[derive(Next, Debug)]
pub enum Search<K: Edge<Answers>>
where
    K::Next: Driven,
{
    Picking(Picking<K>),
    Found(K::Next),
}

#[derive(Asking, Debug)]
pub struct Picking<K: Edge<Answers>>
where
    K::Next: Driven,
{
    #[asks]
    fanned: Fanned<Prompt<Picked>>,
    reading: Reading,
    then: K,
}

impl<K: Edge<Answers>> Edge<K> for Reading
where
    K::Next: Driven,
{
    type Next = Search<K>;

    fn take(self, then: K) -> Search<K> {
        match self.prompts().first() {
            Some(_first) => {
                Search::Picking(Picking { fanned: Fanned::new(self.prompts().to_vec()), reading: self, then })
            }
            None => Search::Found(then.take(Answers::none())),
        }
    }
}

impl<K: Edge<Answers>> State for Picking<K>
where
    K::Next: Driven,
{
    type Next = K::Next;

    fn next(self, fanned: <Self::Asks as Request>::Answer) -> K::Next {
        self.then.take(self.reading.quoted(fanned))
    }
}
