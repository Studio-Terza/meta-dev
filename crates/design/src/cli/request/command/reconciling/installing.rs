use cargo_ports::Install;
use design_ports::HookInstall;
use dispatch_ports::{Printed, Ran};
use file_ports::Location;
use gh_ports::CommitSha;
use git_ports::{Fetch, WorktreeAdd, WorktreeRemove};
use machine::{Boxed, Driven, Edge, Make, Next, Refusal, Written, steps};
use newtype::Wrapping;

use super::state::{Carrying, Installed, Reconciled, Reconciles, Site, Unmade};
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

#[derive(Next, Debug)]
pub enum Fetched<K: Edge<Result<Reconciled, Failure>>>
where
    K::Next: Driven,
{
    Done(K::Next),
    Adding(Boxed<Adding<K>>),
}

#[derive(Next, Debug)]
pub enum Added<K: Edge<Result<Reconciled, Failure>>>
where
    K::Next: Driven,
{
    Done(K::Next),
    Building(Boxed<Building<K>>),
}

#[derive(Next, Debug)]
pub enum Cleaned<K: Edge<Result<Reconciled, Failure>>>
where
    K::Next: Driven,
{
    Done(K::Next),
    Hooking(Boxed<Hooking<K>>),
}

impl Installer {
    const PACKAGE: &'static str = "crates/lint";

    fn ran(ran: Option<Ran>, step: InstallStep) -> Result<Printed, Unmade> {
        match ran {
            Some(Ran::Succeeded(printed)) => Ok(printed),
            Some(Ran::Failed(_printed, complained)) => {
                let said = Some(complained.into_inner()).filter(|text| !text.is_empty()).map(Complaint::new);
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
        let Site { scratch, workspace, .. } = site;
        let checkout = scratch.joined(&Given::new(Location::from(format!("install-{head}"))));
        let fetch = Fetch { directory: reconciles.origin.checkout.inner().clone() };
        Begun { scratch: Make(scratch.file()), fetch, steps: Steps { reconciles, planned, head, checkout, workspace } }
    }
}

impl<K: Edge<Result<Reconciled, Failure>>> Steps<K>
where
    K::Next: Driven,
{
    fn failed(self, unmade: Unmade) -> K::Next {
        self.reconciles.installed(self.planned, Err(unmade))
    }

    fn repository(&self) -> Location {
        self.reconciles.origin.checkout.inner().clone()
    }
}

#[steps]
impl Installer {
    #[asks(scratch: Make, fetch: Fetch)]
    pub fn begun<K: Edge<Result<Reconciled, Failure>>>(
        steps: Steps<K>,
        made: Result<Written, Refusal>,
        fetched: Option<Ran>,
    ) -> Fetched<K>
    where
        K::Next: Driven,
    {
        let ready = made.map_err(|_unmade| Unmade::from(InstallStep::Checkout));
        match ready.and_then(|_made| Installer::ran(fetched, InstallStep::Fetch)) {
            Ok(_printed) => {
                let add = WorktreeAdd { checkout: steps.checkout.inner().clone(), directory: steps.repository() };
                Fetched::Adding(Boxed::new(Adding { add, steps }))
            }
            Err(unmade) => Fetched::Done(steps.failed(unmade)),
        }
    }

    #[asks(add: WorktreeAdd)]
    pub fn adding<K: Edge<Result<Reconciled, Failure>>>(steps: Steps<K>, added: Option<Ran>) -> Added<K>
    where
        K::Next: Driven,
    {
        match Installer::ran(added, InstallStep::Checkout) {
            Ok(_printed) => {
                let package = Location::from(Installer::PACKAGE);
                let install = Install { package, head: steps.head, directory: steps.checkout.inner().clone() };
                Added::Building(Boxed::new(Building { install, steps }))
            }
            Err(unmade) => Added::Done(steps.failed(unmade)),
        }
    }

    #[asks(install: Install)]
    pub fn building<K: Edge<Result<Reconciled, Failure>>>(steps: Steps<K>, built: Option<Ran>) -> Cleaning<K>
    where
        K::Next: Driven,
    {
        let removal =
            WorktreeRemove::Forced { checkout: steps.checkout.inner().clone(), directory: steps.repository() };
        Cleaning { removal, built: Installer::ran(built, InstallStep::Build), steps }
    }

    #[asks(removal: WorktreeRemove)]
    pub fn cleaning<K: Edge<Result<Reconciled, Failure>>>(
        built: Result<Printed, Unmade>,
        steps: Steps<K>,
        removed: Option<Ran>,
    ) -> Cleaned<K>
    where
        K::Next: Driven,
    {
        match built.and(Installer::ran(removed, InstallStep::Unchecked)) {
            Ok(_printed) => {
                let hooks = HookInstall { directory: steps.workspace.inner().clone() };
                Cleaned::Hooking(Boxed::new(Hooking { hooks, steps }))
            }
            Err(unmade) => Cleaned::Done(steps.failed(unmade)),
        }
    }

    #[asks(hooks: HookInstall)]
    pub fn hooking<K: Edge<Result<Reconciled, Failure>>>(steps: Steps<K>, hooked: Option<Ran>) -> K::Next
    where
        K::Next: Driven,
    {
        let made = Installer::ran(hooked, InstallStep::Hooks).map(|_printed| Installed);
        steps.reconciles.installed(steps.planned, made)
    }
}
