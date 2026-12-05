mod boundary;

use claude_ports::{Long, Prompt, Reply, Unreplied};
use design_messages::{Quote, Said};
use dispatch_ports::Unanswered;
use file_ports::Text;
use invariants::Ignoring;
use json_ports::Json;
use machine::{Driven, Edge, Fanned, Next, Refusal, Write, Written, steps};
use transcript_ports::Body;

use super::answers::{Answers, Moment, Unread};
use super::brute::{Asked, Brute, Picking, Reading, Search};
use crate::cli::request::Place;
use crate::cli::request::ignored::Ignored;
pub use boundary::{Census, Picked, Planted, Tree};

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

#[derive(Next, Debug)]
pub enum Looked<K: Edge<Answers>>
where
    K::Next: Driven,
{
    Seeking(Seeking<K>),
    Picking(Picking<K>),
    Found(K::Next),
}

#[derive(Next, Debug)]
pub enum Filed<K: Edge<Answers>>
where
    K::Next: Driven,
{
    Filing(Filing<K>),
    Found(K::Next),
}

#[derive(Debug)]
pub struct Grove;

#[derive(Clone, Copy, Debug)]
pub struct Looking<'asked> {
    pub scratch: &'asked Place,
    pub said: &'asked Body,
    pub moment: Moment,
    pub history: &'asked [Said],
    pub file: &'asked Place,
}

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

    pub fn looked<K>(asked: Looking<'_>, tree: Option<Tree>, then: K) -> Looked<K>
    where
        K: Edge<Answers>,
        K::Next: Driven,
    {
        let Looking { scratch, said, moment, history, file } = asked;
        match tree.filter(|planted| planted.planted().is_some()) {
            Some(planted) => {
                let fresh = planted.since(history);
                let attaching = fresh.first().map(|_first| planted.attaching(&fresh, scratch));
                let searching = planted.searching(said, moment, scratch);
                let owned = history.to_vec();
                let kept = file.clone();
                Looked::Seeking(Seeking {
                    searching,
                    attaching,
                    tree: planted,
                    history: owned,
                    fresh,
                    file: kept,
                    then,
                })
            }
            None => match Brute::searched(scratch, said, moment, history, then) {
                Search::Picking(picking) => Looked::Picking(picking),
                Search::Found(next) => Looked::Found(next),
            },
        }
    }

    #[asks(searching: Prompt, attaching: Option<Prompt>)]
    pub fn seeking<K: Edge<Answers>>(
        tree: &Tree,
        history: &[Said],
        fresh: &[Said],
        file: &Place,
        then: K,
        searched: Result<Reply, Unanswered<Unreplied>>,
        attached: Option<Result<Reply, Unanswered<Unreplied>>>,
    ) -> Filed<K>
    where
        K::Next: Driven,
    {
        let read = [searched.ignoring(Ignored::Unreplied).and_then(|reply| tree.ruled(&reply, history))];
        let grown: Vec<Option<Tree>> = attached
            .into_iter()
            .map(|reply| reply.ignoring(Ignored::Unreplied).and_then(|heard| tree.clone().grown(&heard, fresh)))
            .collect();
        let unread = Unread::of(&read).and(&grown);
        let [rulings] = read;
        let answers = Answers::ruled(rulings.unwrap_or_default(), unread);
        let written =
            grown.into_iter().flatten().find_map(|kept| Json::Compact.written(&kept).ignoring(Ignored::Ungrafted));
        match written {
            Some(json) => Filed::Filing(Filing { write: Write(file.file(), Text::new(json)), answers, then }),
            None => Filed::Found(then.take(answers)),
        }
    }

    #[asks(write: Write)]
    pub fn filing<K: Edge<Answers>>(answers: Answers, then: K, written: Result<Written, Refusal>) -> K::Next
    where
        K::Next: Driven,
    {
        let _kept: Option<Written> = written.ignoring(Ignored::Ungrafted);
        then.take(answers)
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
        let read = [searched.ignoring(Ignored::Unreplied).and_then(|reply| tree.picked(&reply, history))];
        let unread = Unread::of(&read);
        let [heard] = read;
        let picked = heard.unwrap_or_default();
        let reading = asked.reading(picked.filed(), scratch);
        match reading.prompts().first() {
            Some(_first) => {
                let fanned = Fanned(reading.prompts().to_vec());
                Quoted::Quoting(Quoting { fanned, reading, picked, unread, then })
            }
            None => Quoted::Found(then.take(Answers::ruled(Vec::new(), unread))),
        }
    }

    #[asks(fanned: Fanned<Prompt>)]
    pub fn quoting<K: Edge<Answers>>(
        reading: &Reading,
        picked: &Picked,
        unread: Unread,
        then: K,
        fanned: Vec<Result<Reply, Unanswered<Unreplied>>>,
    ) -> K::Next
    where
        K::Next: Driven,
    {
        let replies: Vec<Option<Reply>> = fanned.into_iter().map(|reply| reply.ignoring(Ignored::Unreplied)).collect();
        let read = reading.quoted(&replies);
        let counted = unread.and(&read);
        let quoted: Vec<Quote> = read.into_iter().flatten().flatten().collect();
        then.take(Answers::ruled(picked.ruled(&quoted), counted))
    }
}
