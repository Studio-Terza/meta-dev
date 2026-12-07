use claude_ports::{Long, Reply, Unreplied};
use design_messages::Said;
use dispatch_ports::Unanswered;
use file_ports::Text;
use invariants::Ignoring;
use json_ports::Json;
use machine::{Boxed, Driven, Edge, Fanned, Next, Read, Refusal, Write, Written, steps};
use newtype::Wrapping;

use super::super::answers::Unread;
use super::boundary::consolidation::{Applied, Operation, Pass, Rejection};
use super::boundary::{Label, Tree};
use crate::cli::Count;
use crate::cli::request::Place;
use crate::cli::request::ignored::Ignored;

#[derive(Debug)]
pub struct Consolidator;

#[derive(Debug)]
pub struct Round {
    pub history: Vec<Said>,
    pub done: Vec<Label>,
    pub scratch: Place,
    pub file: Place,
}

#[derive(Debug)]
pub struct Consolidated {
    pub tree: Tree,
    pub rounds: Count,
    pub passes: Count,
    pub rejected: Vec<Rejection>,
    pub unread: Unread,
    pub refused: Option<Refusal>,
}

#[derive(Debug)]
pub struct Tally {
    rounds: Count,
    passes: Count,
    rejected: Vec<Rejection>,
    unread: Unread,
}

#[derive(Next, Debug)]
pub enum Consolidating<K: Edge<Consolidated>>
where
    K::Next: Driven,
{
    Found(K::Next),
    Passing(Boxed<Passing<K>>),
    Rereading(Boxed<Rereading<K>>),
    Settling(Boxed<Settling<K>>),
    Writing(Boxed<Writing<K>>),
}

impl Consolidator {
    const WIDTH: usize = 8;
    const ROUNDS: usize = 16;

    pub fn begun<K>(tree: Tree, round: Round, then: K) -> Consolidating<K>
    where
        K: Edge<Consolidated>,
        K::Next: Driven,
    {
        Consolidator::next(tree, round, Tally::none(), then)
    }

    fn next<K>(tree: Tree, round: Round, tally: Tally, then: K) -> Consolidating<K>
    where
        K: Edge<Consolidated>,
        K::Next: Driven,
    {
        let passes: Vec<Pass> =
            tree.passes(&round.history, &round.done, &round.scratch).into_iter().take(Consolidator::WIDTH).collect();
        match (passes.first(), tally.rounds.into_inner() < Consolidator::ROUNDS) {
            (Some(_first), true) => {
                let fanned = Fanned(passes.iter().map(|pass| pass.long().clone()).collect());
                Consolidating::Passing(Boxed::new(Passing { fanned, passes, tree, round, tally, then }))
            }
            (None, _) | (Some(_), false) => Consolidating::Found(then.take(tally.consolidated(tree, None))),
        }
    }

    fn written<K>(applied: Applied, round: Round, tally: Tally, then: K) -> Consolidating<K>
    where
        K: Edge<Consolidated>,
        K::Next: Driven,
    {
        let rejecting = tally.rejecting(applied.rejected);
        match Json::Compact.written(&applied.tree).ignoring(Ignored::Ungrafted) {
            Some(json) => {
                let write = Write(round.file.file(), Text::new(json));
                let tree = applied.tree;
                Consolidating::Writing(Boxed::new(Writing { write, tree, round, tally: rejecting, then }))
            }
            None => Consolidating::Found(then.take(rejecting.consolidated(applied.tree, None))),
        }
    }
}

#[steps]
impl Consolidator {
    #[asks(fanned: Fanned<Long>)]
    pub fn passing<K: Edge<Consolidated>>(
        passes: Vec<Pass>,
        tree: Tree,
        round: Round,
        tally: Tally,
        then: K,
        fanned: Vec<Result<Reply, Unanswered<Unreplied>>>,
    ) -> Consolidating<K>
    where
        K::Next: Driven,
    {
        let listed: Vec<Option<Vec<Operation>>> =
            fanned.iter().map(|reply| reply.as_ref().ignoring(Ignored::Unreplied).and_then(Pass::operations)).collect();
        let counted = tally.read(Unread::of(fanned, &listed), Count::new(passes.len()));
        if listed.iter().any(Option::is_some) {
            let read = Read(round.file.file());
            Consolidating::Rereading(Boxed::new(Rereading { read, passes, listed, tree, round, tally: counted, then }))
        } else {
            Consolidating::Found(then.take(counted.consolidated(tree, None)))
        }
    }

    #[asks(read: Read)]
    pub fn rereading<K: Edge<Consolidated>>(
        passes: &[Pass],
        listed: Vec<Option<Vec<Operation>>>,
        tree: Tree,
        round: Round,
        tally: Tally,
        then: K,
        read: Result<Text, Refusal>,
    ) -> Consolidating<K>
    where
        K::Next: Driven,
    {
        let fresh = Tree::read(read).unwrap_or(tree);
        let applied = passes
            .iter()
            .zip(listed)
            .fold(Applied::kept(fresh), |applied, (pass, operations)| applied.passed(pass, operations, &round.history));
        match applied.tree.whole(&applied.crossing, &round.scratch) {
            Some(whole) => {
                let long = whole.long();
                Consolidating::Settling(Boxed::new(Settling { long, applied, round, tally, then }))
            }
            None => Consolidator::written(applied, round, tally, then),
        }
    }

    #[asks(long: Long)]
    pub fn settling<K: Edge<Consolidated>>(
        applied: Applied,
        round: Round,
        tally: Tally,
        then: K,
        placed: Result<Reply, Unanswered<Unreplied>>,
    ) -> Consolidating<K>
    where
        K::Next: Driven,
    {
        let operations = placed.as_ref().ignoring(Ignored::Unreplied).and_then(Pass::operations);
        let counted = tally.read(Unread::none().counted(placed, operations.as_ref()), Count::new(1));
        let Applied { tree, rejected, .. } = applied;
        let settled = tree.placed(operations.unwrap_or_default(), &round.history);
        let kept = Applied { rejected: rejected.into_iter().chain(settled.rejected).collect(), ..settled };
        Consolidator::written(kept, round, counted, then)
    }

    #[asks(write: Write)]
    pub fn writing<K: Edge<Consolidated>>(
        tree: Tree,
        round: Round,
        tally: Tally,
        then: K,
        written: Result<Written, Refusal>,
    ) -> Consolidating<K>
    where
        K::Next: Driven,
    {
        match written {
            Ok(_written) => Consolidator::next(tree, round, tally.rounded(), then),
            Err(refused) => Consolidating::Found(then.take(tally.consolidated(tree, Some(refused)))),
        }
    }
}

impl Tally {
    fn none() -> Tally {
        Tally { rounds: Count::new(0), passes: Count::new(0), rejected: Vec::new(), unread: Unread::none() }
    }

    fn read(self, unread: Unread, passes: Count) -> Tally {
        let total = Count::new(self.passes.into_inner().saturating_add(passes.into_inner()));
        Tally { unread: self.unread.plus(unread), passes: total, ..self }
    }

    fn rejecting(self, rejected: Vec<Rejection>) -> Tally {
        Tally { rejected: self.rejected.into_iter().chain(rejected).collect(), ..self }
    }

    fn rounded(self) -> Tally {
        Tally { rounds: Count::new(self.rounds.into_inner().saturating_add(1)), ..self }
    }

    fn consolidated(self, tree: Tree, refused: Option<Refusal>) -> Consolidated {
        let Tally { rounds, passes, rejected, unread } = self;
        Consolidated { tree, rounds, passes, rejected, unread, refused }
    }
}
