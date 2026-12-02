mod boundary;

use claude_ports::{Prompt, Reply, Unreplied};
use design_messages::{Quote, Said};
use dispatch_ports::Unanswered;
use invariants::Ignoring;
use machine::{Driven, Edge, Fanned, Next, State};
use newtype::Wrapping;
use transcript_ports::Body;

use crate::cli::request::Place;
use crate::cli::request::ignored::Ignored;
pub use boundary::{Answers, Moment};
use boundary::{Asked as Question, Reading};

#[derive(Next, Debug)]
pub enum Search<'history, K: Edge<Option<Answers>>>
where
    K::Next: Driven,
{
    Picking(Picking<'history, K>),
    Found(K::Next),
}

#[derive(Next, Debug)]
pub enum Picked<K: Edge<Option<Answers>>>
where
    K::Next: Driven,
{
    Narrowing(Narrowing<K>),
    Found(K::Next),
}

#[derive(State, Debug)]
#[state(to = Picked<K>, by = Picking::picked)]
pub struct Picking<'history, K: Edge<Option<Answers>>>
where
    K::Next: Driven,
{
    #[asks]
    fanned: Fanned<Prompt>,
    reading: Reading<'history>,
    asked: Question,
    scratch: Place,
    then: K,
}

#[derive(State, Debug)]
#[state(to = K::Next, by = Narrowing::narrowed)]
pub struct Narrowing<K: Edge<Option<Answers>>>
where
    K::Next: Driven,
{
    #[asks]
    trimming: Prompt,
    quoted: Vec<Quote>,
    then: K,
}

impl Answers {
    pub fn searched<'history, K>(
        scratch: &Place,
        said: &Body,
        moment: Moment,
        history: &'history [Said],
        then: K,
    ) -> Search<'history, K>
    where
        K: Edge<Option<Answers>>,
        K::Next: Driven,
    {
        let asked = Question::new(said, moment);
        let reading = asked.reading(history, scratch);
        match reading.prompts().first() {
            Some(_first) => Search::Picking(Picking {
                fanned: Fanned(reading.prompts().to_vec()),
                reading,
                asked,
                scratch: scratch.clone(),
                then,
            }),
            None => Search::Found(then.take(None)),
        }
    }
}

impl<K: Edge<Option<Answers>>> Picking<'_, K>
where
    K::Next: Driven,
{
    fn picked(self, fanned: Vec<Result<Reply, Unanswered<Unreplied>>>) -> Picked<K> {
        let replies: Vec<Option<Reply>> = fanned.into_iter().map(|reply| reply.ignoring(Ignored::Unreplied)).collect();
        let quoted: Vec<Quote> = self.reading.quoted(&replies).into_iter().flatten().collect();
        match quoted.first() {
            Some(_first) => {
                let trimming = Prompt::new(&self.asked.trimming(&quoted), self.scratch.inner());
                Picked::Narrowing(Narrowing { trimming, quoted, then: self.then })
            }
            None => Picked::Found(self.then.take(None)),
        }
    }
}

impl<K: Edge<Option<Answers>>> Narrowing<K>
where
    K::Next: Driven,
{
    fn narrowed(self, trimmed: Result<Reply, Unanswered<Unreplied>>) -> K::Next {
        let kept = trimmed.ignoring(Ignored::Unreplied).and_then(|reply| Answers::kept(&reply, &self.quoted));
        self.then.take(kept)
    }
}
