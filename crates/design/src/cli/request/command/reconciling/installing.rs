use cargo_ports::Install;
use design_ports::{HookInstall, InstalledHead};
use dispatch_ports::Ran;
use file_ports::{Location, Root};
use gh_ports::CommitSha;
use git_ports::{Fetch, WorktreeAdd, WorktreeRemove};
use machine::{Boxed, Driven, Edge, Make, State};
use machine_derive::{Asking, Next};
use newtype::Newtype;

use super::state::{Carrying, Installed, Reconciled, Unlocking, Unmade};
use super::{Queuing, Reconciles};
use crate::cli::failure::Failure;
use crate::cli::request::{Complaint, InstallStep};

#[derive(Debug)]
pub struct Site {
    scratch: Root,
    workspace: Root,
}

#[derive(Clone, Copy, Debug)]
struct Stepped;

#[derive(Debug)]
pub struct Steps<K> {
    reconciles: Reconciles<K>,
    planned: Carrying,
    head: CommitSha,
}

#[derive(Next, Debug)]
pub enum Fetched<K: Edge<Result<Reconciled, Failure>>>
where
    K::Next: Driven,
{
    Done(Boxed<Unlocking<K>>),
    Adding(Boxed<Adding<K>>),
}

#[derive(Next, Debug)]
pub enum Added<K: Edge<Result<Reconciled, Failure>>>
where
    K::Next: Driven,
{
    Done(Boxed<Unlocking<K>>),
    Building(Boxed<Building<K>>),
}

#[derive(Next, Debug)]
pub enum Cleaned<K: Edge<Result<Reconciled, Failure>>>
where
    K::Next: Driven,
{
    Done(Boxed<Unlocking<K>>),
    Hooking(Boxed<Hooking<K>>),
}

impl Site {
    const PACKAGE: &'static str = "crates/lint";

    pub fn new(scratch: Root, workspace: Root) -> Site {
        Site { scratch, workspace }
    }

    pub fn installed(&self) -> InstalledHead {
        InstalledHead::new(Location::from(&self.workspace))
    }

    fn checkout(&self, head: CommitSha) -> Location {
        self.scratch.joined(&Location::from(format!("install-{head}")))
    }

    fn built(&self, head: CommitSha) -> Install {
        Install::new(Location::from(Site::PACKAGE), head, self.checkout(head))
    }

    fn hooks(&self) -> HookInstall {
        HookInstall::new(Location::from(&self.workspace))
    }

    fn ran(ran: Option<Ran>, step: InstallStep) -> Result<Stepped, Unmade> {
        match ran {
            Some(Ran::Succeeded(_printed)) => Ok(Stepped),
            Some(Ran::Failed(_printed, complained)) => {
                let said = Some(complained.to_string()).filter(|text| !text.is_empty()).map(Complaint::new);
                Err(Unmade::said(step, said))
            }
            Some(Ran::Overdue) | None => Err(Unmade::from(step)),
        }
    }
}

impl<K: Edge<Result<Reconciled, Failure>>> Edge<CommitSha> for Queuing<K>
where
    K::Next: Driven,
{
    type Next = Begun<K>;

    fn take(self, head: CommitSha) -> Begun<K> {
        let Queuing { reconciles, planned } = self;
        Begun {
            scratch: Make::new(Location::from(&reconciles.site.scratch)),
            fetch: reconciles.origin.fetch(),
            steps: Steps { reconciles, planned, head },
        }
    }
}

impl<K: Edge<Result<Reconciled, Failure>>> Steps<K>
where
    K::Next: Driven,
{
    fn ended(self, made: Result<Installed, Unmade>) -> Unlocking<K> {
        self.reconciles.ending.installed(self.planned, made)
    }

    fn failed(self, unmade: Unmade) -> Boxed<Unlocking<K>> {
        Boxed::new(self.ended(Err(unmade)))
    }
}

#[derive(Asking, Debug)]
pub struct Begun<K: Edge<Result<Reconciled, Failure>>>
where
    K::Next: Driven,
{
    #[asks]
    scratch: Make,
    #[asks]
    fetch: Fetch,
    steps: Steps<K>,
}

#[derive(Asking, Debug)]
pub struct Adding<K: Edge<Result<Reconciled, Failure>>>
where
    K::Next: Driven,
{
    #[asks]
    add: WorktreeAdd,
    steps: Steps<K>,
}

#[derive(Asking, Debug)]
pub struct Building<K: Edge<Result<Reconciled, Failure>>>
where
    K::Next: Driven,
{
    #[asks]
    install: Install,
    steps: Steps<K>,
}

#[derive(Asking, Debug)]
pub struct Cleaning<K: Edge<Result<Reconciled, Failure>>>
where
    K::Next: Driven,
{
    #[asks]
    removal: WorktreeRemove,
    built: Result<Stepped, Unmade>,
    steps: Steps<K>,
}

#[derive(Asking, Debug)]
pub struct Hooking<K: Edge<Result<Reconciled, Failure>>>
where
    K::Next: Driven,
{
    #[asks]
    hooks: HookInstall,
    steps: Steps<K>,
}

impl<K: Edge<Result<Reconciled, Failure>>> State for Begun<K>
where
    K::Next: Driven,
{
    type Next = Fetched<K>;

    fn next(self, BegunAsks { scratch: made, fetch: fetched }: Self::Answer) -> Fetched<K> {
        let steps = self.steps;
        let ready = made.map_err(|_unmade| Unmade::from(InstallStep::Checkout));
        match ready.and_then(|_made| Site::ran(fetched, InstallStep::Fetch)) {
            Ok(Stepped) => {
                let add = steps.reconciles.origin.adding(steps.reconciles.site.checkout(steps.head));
                Fetched::Adding(Boxed::new(Adding { add, steps }))
            }
            Err(unmade) => Fetched::Done(steps.failed(unmade)),
        }
    }
}

impl<K: Edge<Result<Reconciled, Failure>>> State for Adding<K>
where
    K::Next: Driven,
{
    type Next = Added<K>;

    fn next(self, added: Self::Answer) -> Added<K> {
        let steps = self.steps;
        match Site::ran(added, InstallStep::Checkout) {
            Ok(Stepped) => {
                let install = steps.reconciles.site.built(steps.head);
                Added::Building(Boxed::new(Building { install, steps }))
            }
            Err(unmade) => Added::Done(steps.failed(unmade)),
        }
    }
}

impl<K: Edge<Result<Reconciled, Failure>>> State for Building<K>
where
    K::Next: Driven,
{
    type Next = Cleaning<K>;

    fn next(self, built: Self::Answer) -> Cleaning<K> {
        let steps = self.steps;
        let removal = steps.reconciles.origin.removing(steps.reconciles.site.checkout(steps.head));
        Cleaning { removal, built: Site::ran(built, InstallStep::Build), steps }
    }
}

impl<K: Edge<Result<Reconciled, Failure>>> State for Cleaning<K>
where
    K::Next: Driven,
{
    type Next = Cleaned<K>;

    fn next(self, removed: Self::Answer) -> Cleaned<K> {
        let Cleaning { built, steps, .. } = self;
        match built.and(Site::ran(removed, InstallStep::Unchecked)) {
            Ok(Stepped) => {
                let hooks = steps.reconciles.site.hooks();
                Cleaned::Hooking(Boxed::new(Hooking { hooks, steps }))
            }
            Err(unmade) => Cleaned::Done(steps.failed(unmade)),
        }
    }
}

impl<K: Edge<Result<Reconciled, Failure>>> State for Hooking<K>
where
    K::Next: Driven,
{
    type Next = Unlocking<K>;

    fn next(self, hooked: Self::Answer) -> Unlocking<K> {
        self.steps.ended(Site::ran(hooked, InstallStep::Hooks).map(|Stepped| Installed))
    }
}
