mod boundary;

use claude_ports::{Long, Prompt, Reply, Unreplied};
use design_messages::{Quote, Said};
use dispatch_ports::Unanswered;
use file_ports::Text;
use invariants::Ignoring;
use json_ports::Json;
use machine::{Boxed, Driven, Edge, Next, Refusal, Write, Written, steps};
use transcript_ports::Body;

use super::answers::{Answers, Moment, Picking, Search, Unread};
use crate::cli::request::Place;
use crate::cli::request::ignored::Ignored;
use boundary::NodeId;
pub use boundary::{Census, Planted, Tree};

#[derive(Next, Debug)]
pub enum Looked<K: Edge<Answers>>
where
    K::Next: Driven,
{
    Seeking(Boxed<Seeking<K>>),
    Picking(Picking<K>),
    Found(K::Next),
}

#[derive(Debug)]
pub struct Grove;

#[derive(Debug)]
pub struct Seen {
    tree: Tree,
    history: Vec<Said>,
    fresh: Vec<Said>,
    said: Body,
    moment: Moment,
    scratch: Place,
    file: Place,
}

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
        then.take(Planted::of(Tree::default(), built, history))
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
                let seen = Seen {
                    tree: planted,
                    history: history.to_vec(),
                    fresh,
                    said: said.clone(),
                    moment,
                    scratch: scratch.clone(),
                    file: file.clone(),
                };
                Looked::Seeking(Boxed::new(Seeking { searching, attaching, seen, then }))
            }
            None => match Answers::searched(scratch, said, moment, history, then) {
                Search::Picking(picking) => Looked::Picking(picking),
                Search::Found(next) => Looked::Found(next),
            },
        }
    }

    #[asks(searching: Prompt, attaching: Option<Prompt>)]
    pub fn seeking<K: Edge<Answers>>(
        seen: &Seen,
        then: K,
        searched: Result<Reply, Unanswered<Unreplied>>,
        attached: Option<Result<Reply, Unanswered<Unreplied>>>,
    ) -> Narrowing<K>
    where
        K::Next: Driven,
    {
        let Seen { tree, history, fresh, said, moment, scratch, file } = seen;
        let picked = searched.as_ref().ignoring(Ignored::Unreplied).and_then(Tree::picked);
        let grown = attached
            .as_ref()
            .and_then(|reply| reply.as_ref().ignoring(Ignored::Unreplied))
            .and_then(|heard| tree.clone().grown(heard, fresh));
        let searching = Unread::none().counted(searched, picked.as_ref());
        let unread = attached.map_or(searching, |reply| searching.counted(reply, grown.as_ref()));
        let current = grown.as_ref().unwrap_or(tree);
        let added = grown.as_ref().map_or_default(|kept| kept.added(tree));
        let named: Vec<NodeId> = picked.unwrap_or_default().into_iter().chain(added).collect();
        let quotes = current.quoted(&named, history);
        let sifting = Tree::sifting(said, *moment, &quotes, scratch);
        let json = grown.and_then(|kept| Json::Compact.written(&kept).ignoring(Ignored::Ungrafted));
        let write = json.map(|written| Write(file.file(), Text::new(written)));
        Narrowing { sifting, write, quotes, unread, then }
    }

    #[asks(sifting: Option<Prompt>, write: Option<Write>)]
    pub fn narrowing<K: Edge<Answers>>(
        quotes: &[Quote],
        unread: Unread,
        then: K,
        sifted: Option<Result<Reply, Unanswered<Unreplied>>>,
        written: Option<Result<Written, Refusal>>,
    ) -> K::Next
    where
        K::Next: Driven,
    {
        let _kept: Option<Written> = written.and_then(|wrote| wrote.ignoring(Ignored::Ungrafted));
        let read: Option<Vec<Quote>> = sifted
            .as_ref()
            .and_then(|reply| reply.as_ref().ignoring(Ignored::Unreplied))
            .and_then(|heard| Tree::sifted(heard, quotes));
        let counted = sifted.map_or(unread, |reply| unread.counted(reply, read.as_ref()));
        then.take(Answers::found(read.unwrap_or_default(), counted))
    }
}
