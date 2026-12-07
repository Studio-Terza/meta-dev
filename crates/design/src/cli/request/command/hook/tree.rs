mod boundary;
mod consolidating;

use claude_ports::{Long, Prompt, Reply, Unreplied};
use design_messages::{Quote, Said};
use dispatch_ports::Unanswered;
use file_ports::Text;
use invariants::Ignoring;
use json_ports::Json;
use machine::{Boxed, Driven, Edge, Fanned, Next, Refusal, Write, Written, steps};
use timer_ports::Elapsed;
use transcript_ports::Body;

use super::answers::{Answers, Asked, Moment, Overruling, Picking, Reading, Search, Shelf, Unread};
use crate::cli::request::Place;
use crate::cli::request::ignored::Ignored;
use boundary::Picks;
pub use boundary::consolidation::Rejection;
pub use boundary::{Census, Label, Planted, Tree};
pub use consolidating::{Consolidated, Consolidating, Consolidator, Round};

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
    Quoting(Boxed<Quoting<K>>),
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

#[derive(Debug)]
pub struct Found {
    unread: Unread,
    shelves: Vec<Shelf>,
    overruled: Vec<Overruling>,
    seeking: Elapsed,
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
                    asked: Asked::new(said, moment),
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
    ) -> Quoted<K>
    where
        K::Next: Driven,
    {
        let Seen { tree, history, fresh, asked, scratch, file } = seen;
        let picked = searched.as_ref().ignoring(Ignored::Unreplied).and_then(|reply| tree.picked(reply, history));
        let grown = attached
            .as_ref()
            .and_then(|reply| reply.as_ref().ignoring(Ignored::Unreplied))
            .and_then(|heard| tree.clone().grown(heard, fresh));
        let seeking = Answers::slowest([&searched].into_iter().chain(attached.as_ref()));
        let searching = Unread::none().counted(searched, picked.as_ref());
        let unread = attached.map_or(searching, |reply| searching.counted(reply, grown.as_ref()));
        let Picks { said, shelves, overruled } = picked.unwrap_or_else(Picks::none);
        let reading = asked.reading(&Tree::among(said, fresh), scratch);
        let json = grown.and_then(|kept| Json::Compact.written(&kept).ignoring(Ignored::Ungrafted));
        let write = json.map(|written| Write(file.file(), Text::new(written)));
        match reading.prompts().first() {
            Some(_first) => {
                let fanned = Fanned(reading.prompts().to_vec());
                let found = Found { unread, shelves, overruled, seeking };
                Quoted::Quoting(Boxed::new(Quoting { fanned, write, reading, found, then }))
            }
            None => Quoted::Found(
                then.take(Answers::found(Vec::new(), unread).timed(seeking, Answers::slowest(std::iter::empty()))),
            ),
        }
    }

    #[asks(fanned: Fanned<Prompt>, write: Option<Write>)]
    pub fn quoting<K: Edge<Answers>>(
        reading: &Reading,
        found: Found,
        then: K,
        fanned: Vec<Result<Reply, Unanswered<Unreplied>>>,
        written: Option<Result<Written, Refusal>>,
    ) -> K::Next
    where
        K::Next: Driven,
    {
        let Found { unread, shelves, overruled, seeking } = found;
        let _kept: Option<Written> = written.and_then(|wrote| wrote.ignoring(Ignored::Ungrafted));
        let quoting = Answers::slowest(&fanned);
        let replies: Vec<Option<Reply>> =
            fanned.iter().map(|reply| reply.as_ref().ignoring(Ignored::Unreplied).cloned()).collect();
        let read = reading.quoted(&replies);
        let counted = unread.plus(Unread::of(fanned, &read));
        let quoted: Vec<Quote> = read.into_iter().flatten().flatten().collect();
        then.take(Answers::found(quoted, counted).shelved(shelves, overruled).timed(seeking, quoting))
    }
}
