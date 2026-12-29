use cargo_ports::Install;
use design_ports::{HookInstall, InstalledHead};
use dispatch_ports::{Printed, Ran};
use file_ports::Location;
use gh_ports::CommitSha;
use git_ports::{Fetch, WorktreeAdd, WorktreeRemove};
use machine::{Boxed, Driven, Edge, Make, Request, State};
use machine_derive::{Asking, Next};
use newtype::{Newtype, Wrapping};

use super::state::{Carrying, Installed, Reconciled, Unlocking, Unmade};
use super::{Queuing, Reconciles};
use crate::cli::failure::Failure;
use crate::cli::request::{Complaint, Given, Ground, InstallStep, Kept, Place};

#[derive(Debug)]
pub struct Site {
    scratch: Place,
    workspace: Place,
}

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

    pub fn new(ground: &Ground) -> Site {
        Site { scratch: ground.kept(Kept::Agents), workspace: ground.workspace().clone() }
    }

    pub fn installed(&self) -> InstalledHead {
        InstalledHead::new(self.workspace.inner().clone())
    }

    fn checkout(&self, head: CommitSha) -> Place {
        self.scratch.joined(&Given::new(Location::from(format!("install-{head}"))))
    }

    fn built(&self, head: CommitSha) -> Install {
        Install::new(Location::from(Site::PACKAGE), head, self.checkout(head).inner().clone())
    }

    fn hooks(&self) -> HookInstall {
        HookInstall::new(self.workspace.inner().clone())
    }

    fn ran(ran: Option<Ran>, step: InstallStep) -> Result<Printed, Unmade> {
        match ran {
            Some(Ran::Succeeded(printed)) => Ok(printed),
            Some(Ran::Failed(_printed, complained)) => {
                let said = Some(complained.inner().clone()).filter(|text| !text.is_empty()).map(Complaint::new);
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
            scratch: Make::new(reconciles.site.scratch.file()),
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
    built: Result<Printed, Unmade>,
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

    fn next(self, BegunAsks { scratch: made, fetch: fetched }: <Self::Asks as Request>::Answer) -> Fetched<K> {
        let steps = self.steps;
        let ready = made.map_err(|_unmade| Unmade::from(InstallStep::Checkout));
        match ready.and_then(|_made| Site::ran(fetched, InstallStep::Fetch)) {
            Ok(_printed) => {
                let add = steps.reconciles.origin.adding(&steps.reconciles.site.checkout(steps.head));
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

    fn next(self, added: <Self::Asks as Request>::Answer) -> Added<K> {
        let steps = self.steps;
        match Site::ran(added, InstallStep::Checkout) {
            Ok(_printed) => {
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

    fn next(self, built: <Self::Asks as Request>::Answer) -> Cleaning<K> {
        let steps = self.steps;
        let removal = steps.reconciles.origin.removing(&steps.reconciles.site.checkout(steps.head));
        Cleaning { removal, built: Site::ran(built, InstallStep::Build), steps }
    }
}

impl<K: Edge<Result<Reconciled, Failure>>> State for Cleaning<K>
where
    K::Next: Driven,
{
    type Next = Cleaned<K>;

    fn next(self, removed: <Self::Asks as Request>::Answer) -> Cleaned<K> {
        let Cleaning { built, steps, .. } = self;
        match built.and(Site::ran(removed, InstallStep::Unchecked)) {
            Ok(_printed) => {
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

    fn next(self, hooked: <Self::Asks as Request>::Answer) -> Unlocking<K> {
        self.steps.ended(Site::ran(hooked, InstallStep::Hooks).map(|_printed| Installed))
    }
}
