mod boundary;

use claude_ports::{Prompt, Reply, Unreplied};
use design_messages::{Quote, Said};
use dispatch_ports::Unanswered;
use invariants::Ignoring;
use machine::{Driven, Edge, Fanned, Next, steps};
use transcript_ports::Body;

use crate::cli::request::Place;
use crate::cli::request::ignored::Ignored;
pub(crate) use boundary::Moment;
pub use boundary::{Answers, Parts};
use boundary::{Asked as Question, Reading, Unread};

#[derive(Next, Debug)]
pub enum Search<K: Edge<Answers>>
where
    K::Next: Driven,
{
    Picking(Picking<K>),
    Found(K::Next),
}

#[derive(Next, Debug)]
pub enum Picked<K: Edge<Answers>>
where
    K::Next: Driven,
{
    Narrowing(Narrowing<K>),
    Found(K::Next),
}

#[steps]
impl Answers {
    pub fn searched<K>(scratch: &Place, said: &Body, moment: Moment, history: &[Said], then: K) -> Search<K>
    where
        K: Edge<Answers>,
        K::Next: Driven,
    {
        let asked = Question::new(said, moment);
        let reading = asked.reading(history, scratch);
        match reading.prompts().first() {
            Some(_first) => {
                let fanned = Fanned(reading.prompts().to_vec());
                Search::Picking(Picking { fanned, reading, asked, scratch: scratch.clone(), then })
            }
            None => Search::Found(then.take(Answers::none())),
        }
    }

    #[asks(fanned: Fanned<Prompt>)]
    pub fn picking<K: Edge<Answers>>(
        reading: &Reading,
        asked: &Question,
        scratch: &Place,
        then: K,
        fanned: Vec<Result<Reply, Unanswered<Unreplied>>>,
    ) -> Picked<K>
    where
        K::Next: Driven,
    {
        let replies: Vec<Option<Reply>> = fanned.into_iter().map(|reply| reply.ignoring(Ignored::Unreplied)).collect();
        let read = reading.quoted(&replies);
        let unread = Unread::of(&read);
        let quoted: Vec<Quote> = read.into_iter().flatten().flatten().collect();
        match quoted.first() {
            Some(_first) => {
                let trimming = asked.trimming(&quoted, scratch);
                Picked::Narrowing(Narrowing { trimming, quoted, unread, then })
            }
            None => Picked::Found(then.take(Answers::found(Vec::new(), Vec::new(), unread))),
        }
    }

    #[asks(trimming: Prompt)]
    pub fn narrowing<K: Edge<Answers>>(
        quoted: &[Quote],
        unread: Unread,
        then: K,
        trimmed: Result<Reply, Unanswered<Unreplied>>,
    ) -> K::Next
    where
        K::Next: Driven,
    {
        let kept = [trimmed.ignoring(Ignored::Unreplied).and_then(|reply| Answers::kept(&reply, quoted))];
        let counted = unread.and(&kept);
        let [held] = kept;
        then.take(Answers::found(held.unwrap_or_default(), quoted.to_vec(), counted))
    }
}
