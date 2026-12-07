use console_ports::Shown;
use design_messages::{OwnerHistory, Said};
use file_ports::{Naming, Text};
use invariants::Ignoring;
use machine::{Boxed, Edge, Ended, Fetch, File, List, Lock, Make, Next, Read, Refusal, Written, steps};
use newtype::Wrapping;

use super::super::{Barred, Ground, Kept, Local, Place, Spec};
use super::hook::tree::{Consolidated, Consolidating, Consolidator, Label, Rejection, Round, Tree};
use crate::Outcome;
use crate::cli::failure::Failure;
use crate::cli::request::ignored::Ignored;
use crate::cli::uttered::Uttered;

#[derive(Debug)]
pub struct Consolidate;

#[derive(Debug)]
pub struct Spots {
    scratch: Place,
    tree: Place,
}

#[derive(Debug)]
pub struct Gathered {
    tree: Tree,
    history: Vec<Said>,
    spots: Spots,
}

#[derive(Next, Debug)]
pub enum Consolidation {
    Ended(Ended<Result<Uttered, Failure>>),
    Listing(Listing),
    Reading(Reading),
    Merging(Boxed<Consolidating<Finishing>>),
}

#[derive(Edge, Debug)]
#[edge(on = Consolidated, to = Consolidation, by = Finishing::finished)]
pub struct Finishing;

impl Consolidate {
    const SPEC: &'static str = "toml";

    pub fn begun(ground: &Ground) -> Gathering {
        let scratch = ground.kept(Kept::Agents);
        let lock = scratch.joined(&super::super::Given::new(file_ports::Location::from(Consolidate::LOCK)));
        Gathering {
            made: Make(scratch.file()),
            lock: Lock(lock.file()),
            owners: Fetch(OwnerHistory),
            planted: Read(ground.kept(Kept::Tree).file()),
            local: Read(ground.kept(Kept::Local).file()),
            resolve: Resolver { home: ground.resolved(&super::super::Given::default()) },
            spots: Spots { scratch, tree: ground.kept(Kept::Tree) },
        }
    }

    const LOCK: &'static str = "consolidating.lock";

    fn merging(gathered: Gathered, done: Vec<Label>) -> Consolidation {
        let Gathered { tree, history, spots } = gathered;
        let round = Round { history, done, scratch: spots.scratch, file: spots.tree };
        Consolidation::Merging(Boxed::new(Consolidator::begun(tree, round, Finishing)))
    }
}

#[derive(Debug)]
pub struct Resolver {
    home: Place,
}

#[steps]
impl Consolidate {
    #[asks(made: Make, lock: Lock, owners: Fetch<OwnerHistory>, planted: Read, local: Read)]
    pub fn gathering(
        resolve: &Resolver,
        spots: Spots,
        made: Result<Written, Refusal>,
        locked: Result<Written, Refusal>,
        owners: Result<Vec<Said>, Refusal>,
        planted: Result<Text, Refusal>,
        local: Result<Text, Refusal>,
    ) -> Consolidation {
        match (made, locked, owners) {
            (Ok(_made), Ok(_locked), Ok(history)) => {
                match Tree::read(planted).filter(|tree| tree.planted().is_some()) {
                    Some(tree) => {
                        let gathered = Gathered { tree, history, spots };
                        let specs = Local::heard(local).specs.map(|folder| resolve.home.joined(&folder));
                        match specs {
                            Some(folder) => Consolidation::Listing(Listing { listed: List(folder.file()), gathered }),
                            None => Consolidate::merging(gathered, Vec::new()),
                        }
                    }
                    None => Consolidation::Ended(Ended(Err(Failure::Unrooted))),
                }
            }
            (Err(refused), _, _) | (_, Err(refused), _) | (_, _, Err(refused)) => {
                Consolidation::Ended(Ended(Err(Failure::Refused(refused))))
            }
        }
    }

    #[asks(listed: List)]
    pub fn listing(gathered: Gathered, listed: Result<Vec<File>, Refusal>) -> Consolidation {
        let reads = listed
            .ignoring(Ignored::Unbarred)
            .unwrap_or_default()
            .into_iter()
            .filter(|file| file.inner().name(Naming::Extension).is_some_and(|extension| extension == Consolidate::SPEC))
            .map(Read)
            .collect();
        Consolidation::Reading(Reading { reads, gathered })
    }

    #[asks(reads: Vec<Read>)]
    pub fn reading(gathered: Gathered, reads: Vec<Result<Text, Refusal>>) -> Consolidation {
        let specs = Barred::specs(reads);
        let done = specs.iter().flat_map(Spec::merged).map(Wrapping::into_inner).map(Label::new);
        Consolidate::merging(gathered, done.collect())
    }
}

impl Finishing {
    fn finished(self, consolidated: Consolidated) -> Consolidation {
        let Finishing = self;
        let Consolidated { tree, rounds, passes, rejected, unread, refused } = consolidated;
        let dirty = tree.dirty().len();
        let shown = Shown::said(format!(
            "consolidated in {rounds} rounds of {passes} passes; {}; {} replies unread; {dirty} nodes still dirty\n",
            Rejection::shown(&rejected).read(),
            unread.total(),
        ));
        Consolidation::Ended(Ended(match refused {
            Some(refusal) => Err(Failure::Refused(refusal)),
            None => Ok(Uttered::new(shown, Ok(Outcome::Consolidated))),
        }))
    }
}
