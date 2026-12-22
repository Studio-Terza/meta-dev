use cargo_ports::Install;
use design_ports::HookInstall;
use dispatch_ports::{Printed, Ran};
use file_ports::Location;
use gh_ports::CommitSha;
use git_ports::{Fetch, WorktreeAdd, WorktreeRemove};
use machine::{Boxed, Driven, Edge, Make, Refusal, Written};
use machine_derive::{Driven, State};

use super::state::{Carrying, Installed, Reconciled, Reconciles, Site, Unlocking, Unmade};
use crate::cli::failure::Failure;
use crate::cli::request::{Complaint, Given, InstallStep, Place};

#[derive(Debug)]
pub struct Installer;

#[derive(Debug)]
pub struct Steps<K> {
    reconciles: Reconciles<K>,
    planned: Carrying,
    head: CommitSha,
    checkout: Place,
    workspace: Place,
}

#[derive(Driven, Debug)]
pub enum Fetched<K: Edge<Result<Reconciled, Failure>>>
where
    K::Next: Driven,
{
    Done(Boxed<Unlocking<K>>),
    Adding(Boxed<Adding<K>>),
}

#[derive(Driven, Debug)]
pub enum Added<K: Edge<Result<Reconciled, Failure>>>
where
    K::Next: Driven,
{
    Done(Boxed<Unlocking<K>>),
    Building(Boxed<Building<K>>),
}

#[derive(Driven, Debug)]
pub enum Cleaned<K: Edge<Result<Reconciled, Failure>>>
where
    K::Next: Driven,
{
    Done(Boxed<Unlocking<K>>),
    Hooking(Boxed<Hooking<K>>),
}

impl Installer {
    const PACKAGE: &'static str = "crates/lint";

    fn ran(ran: Option<Ran>, step: InstallStep) -> Result<Printed, Unmade> {
        match ran {
            Some(Ran::Succeeded(printed)) => Ok(printed),
            Some(Ran::Failed(_printed, complained)) => {
                let read = Some(complained.read()).filter(|text| !text.is_empty());
                let said = read.map(|text| Complaint::new(text.to_owned()));
                Err(Unmade::said(step, said))
            }
            Some(Ran::Overdue) | None => Err(Unmade::from(step)),
        }
    }
}

impl<K: Edge<Result<Reconciled, Failure>>> Begun<K>
where
    K::Next: Driven,
{
    pub fn started(reconciles: Reconciles<K>, planned: Carrying, head: CommitSha, site: Site) -> Begun<K> {
        let Site { scratch, workspace } = site;
        let checkout = scratch.joined(&Given::new(Location::from(format!("install-{head}"))));
        let fetch = reconciles.origin.checkout.at(|directory| Fetch { directory });
        Begun { scratch: Make(scratch.file()), fetch, steps: Steps { reconciles, planned, head, checkout, workspace } }
    }
}

impl<K: Edge<Result<Reconciled, Failure>>> Steps<K>
where
    K::Next: Driven,
{
    fn failed(self, unmade: Unmade) -> Boxed<Unlocking<K>> {
        Boxed::new(self.reconciles.installed(self.planned, Err(unmade)))
    }

    fn worktree<Held>(&self, built: impl FnOnce(Location, Location) -> Held) -> Held {
        self.checkout.at(|checkout| self.reconciles.origin.checkout.at(|at| built(checkout, at)))
    }
}

#[derive(State, Debug)]
#[state(Next = Fetched<K>, by = Installer::begun)]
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

#[derive(State, Debug)]
#[state(Next = Added<K>, by = Installer::adding)]
pub struct Adding<K: Edge<Result<Reconciled, Failure>>>
where
    K::Next: Driven,
{
    #[asks]
    add: WorktreeAdd,
    steps: Steps<K>,
}

#[derive(State, Debug)]
#[state(Next = Cleaning<K>, by = Installer::building)]
pub struct Building<K: Edge<Result<Reconciled, Failure>>>
where
    K::Next: Driven,
{
    #[asks]
    install: Install,
    steps: Steps<K>,
}

#[derive(State, Debug)]
#[state(Next = Cleaned<K>, by = Installer::cleaning)]
pub struct Cleaning<K: Edge<Result<Reconciled, Failure>>>
where
    K::Next: Driven,
{
    #[asks]
    removal: WorktreeRemove,
    built: Result<Printed, Unmade>,
    steps: Steps<K>,
}

#[derive(State, Debug)]
#[state(Next = Unlocking<K>, by = Installer::hooking)]
pub struct Hooking<K: Edge<Result<Reconciled, Failure>>>
where
    K::Next: Driven,
{
    #[asks]
    hooks: HookInstall,
    steps: Steps<K>,
}

impl Installer {
    pub fn begun<K: Edge<Result<Reconciled, Failure>>>(
        state: Begun<K>,
        made: Result<Written, Refusal>,
        fetched: Option<Ran>,
    ) -> Fetched<K>
    where
        K::Next: Driven,
    {
        let steps = state.steps;
        let ready = made.map_err(|_unmade| Unmade::from(InstallStep::Checkout));
        match ready.and_then(|_made| Installer::ran(fetched, InstallStep::Fetch)) {
            Ok(_printed) => {
                let add = steps.worktree(|checkout, directory| WorktreeAdd { checkout, directory });
                Fetched::Adding(Boxed::new(Adding { add, steps }))
            }
            Err(unmade) => Fetched::Done(steps.failed(unmade)),
        }
    }

    pub fn adding<K: Edge<Result<Reconciled, Failure>>>(state: Adding<K>, added: Option<Ran>) -> Added<K>
    where
        K::Next: Driven,
    {
        let steps = state.steps;
        match Installer::ran(added, InstallStep::Checkout) {
            Ok(_printed) => {
                let package = Location::from(Installer::PACKAGE);
                let install = steps.checkout.at(|directory| Install { package, head: steps.head, directory });
                Added::Building(Boxed::new(Building { install, steps }))
            }
            Err(unmade) => Added::Done(steps.failed(unmade)),
        }
    }

    pub fn building<K: Edge<Result<Reconciled, Failure>>>(state: Building<K>, built: Option<Ran>) -> Cleaning<K>
    where
        K::Next: Driven,
    {
        let steps = state.steps;
        let removal = steps.worktree(|checkout, directory| WorktreeRemove::Forced { checkout, directory });
        Cleaning { removal, built: Installer::ran(built, InstallStep::Build), steps }
    }

    pub fn cleaning<K: Edge<Result<Reconciled, Failure>>>(state: Cleaning<K>, removed: Option<Ran>) -> Cleaned<K>
    where
        K::Next: Driven,
    {
        let Cleaning { built, steps, .. } = state;
        match built.and(Installer::ran(removed, InstallStep::Unchecked)) {
            Ok(_printed) => {
                let hooks = steps.workspace.at(|directory| HookInstall { directory });
                Cleaned::Hooking(Boxed::new(Hooking { hooks, steps }))
            }
            Err(unmade) => Cleaned::Done(steps.failed(unmade)),
        }
    }

    pub fn hooking<K: Edge<Result<Reconciled, Failure>>>(state: Hooking<K>, hooked: Option<Ran>) -> Unlocking<K>
    where
        K::Next: Driven,
    {
        let steps = state.steps;
        let made = Installer::ran(hooked, InstallStep::Hooks).map(|_printed| Installed);
        steps.reconciles.installed(steps.planned, made)
    }
}
