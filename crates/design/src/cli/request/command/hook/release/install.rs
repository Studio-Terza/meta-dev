use file_ports::Location;

use cargo_ports::Install;
use design_ports::HookInstall;
use dispatch_ports::{Printed, Ran};
use file_ports::Files;
use git_ports::{Fetch, WorktreeAdd, WorktreeRemove};
use machine::{Next, State};
use store_ports::Store;

use super::follow::Listing;
use super::landing::{Holding, Installed, Released, Releasing, Settled, Unmade};
use crate::cli::request::{Complaint, Given, InstallStep, Kept, Place};
use newtype::Wrapping;

#[derive(Clone, Copy, Debug)]
pub(super) struct Installing;

#[derive(Debug)]
struct Steps<'ground, F: Files, S: Store> {
    releasing: Releasing<'ground, F, S>,
    released: Result<Released, Holding>,
    checkout: Place,
}

#[derive(Next, Debug)]
pub(super) enum Begun<'ground, F: Files, S: Store> {
    Following(Listing<Settled<'ground, F, S>>),
    Fetching(Fetching<'ground, F, S>),
}

#[derive(Next, Debug)]
pub(super) enum Fetched<'ground, F: Files, S: Store> {
    Following(Listing<Settled<'ground, F, S>>),
    Adding(Adding<'ground, F, S>),
}

#[derive(Next, Debug)]
pub(super) enum Added<'ground, F: Files, S: Store> {
    Following(Listing<Settled<'ground, F, S>>),
    Building(Building<'ground, F, S>),
}

#[derive(Next, Debug)]
pub(super) enum Cleaned<'ground, F: Files, S: Store> {
    Following(Listing<Settled<'ground, F, S>>),
    Hooking(Hooking<'ground, F, S>),
}

#[derive(State, Debug)]
#[state(to = Fetched<'ground, F, S>, by = Fetching::fetched)]
pub(super) struct Fetching<'ground, F: Files, S: Store> {
    #[asks]
    fetch: Fetch,
    steps: Steps<'ground, F, S>,
}

#[derive(State, Debug)]
#[state(to = Added<'ground, F, S>, by = Adding::added)]
pub(super) struct Adding<'ground, F: Files, S: Store> {
    #[asks]
    add: WorktreeAdd,
    steps: Steps<'ground, F, S>,
}

#[derive(State, Debug)]
#[state(to = Cleaning<'ground, F, S>, by = Building::built)]
pub(super) struct Building<'ground, F: Files, S: Store> {
    #[asks]
    install: Install,
    steps: Steps<'ground, F, S>,
}

#[derive(State, Debug)]
#[state(to = Cleaned<'ground, F, S>, by = Cleaning::cleaned)]
pub(super) struct Cleaning<'ground, F: Files, S: Store> {
    #[asks]
    removal: WorktreeRemove,
    built: Result<Printed, Unmade>,
    steps: Steps<'ground, F, S>,
}

#[derive(State, Debug)]
#[state(to = Listing<Settled<'ground, F, S>>, by = Hooking::hooked)]
pub(super) struct Hooking<'ground, F: Files, S: Store> {
    #[asks]
    hooks: HookInstall,
    steps: Steps<'ground, F, S>,
}

impl Installing {
    const PACKAGE: &'static str = "crates/design";
    const CHECKOUT: &'static str = "install-";

    pub(super) fn begun<F: Files, S: Store>(
        releasing: Releasing<'_, F, S>,
        released: Result<Released, Holding>,
    ) -> Begun<'_, F, S> {
        let ground = releasing.ground;
        let workspace = ground.workspace();
        match ground.prepared(&ground.kept(Kept::Agents)) {
            Ok(_scratch) => {
                let named = Given::new(Location::from(format!("{}{}", Self::CHECKOUT, releasing.pull)));
                let checkout = workspace.joined(&Kept::Agents.within()).joined(&named);
                let fetch = Fetch { directory: releasing.repository.inner().clone() };
                Begun::Fetching(Fetching { fetch, steps: Steps { releasing, released, checkout } })
            }
            Err(_unmade) => Begun::Following(Steps::unmade(releasing, released, Unmade::from(InstallStep::Checkout))),
        }
    }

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

impl<'ground, F: Files, S: Store> Steps<'ground, F, S> {
    fn unmade(
        releasing: Releasing<'ground, F, S>,
        released: Result<Released, Holding>,
        unmade: Unmade,
    ) -> Listing<Settled<'ground, F, S>> {
        releasing.following(released, Err(unmade))
    }

    fn failed(self, unmade: Unmade) -> Listing<Settled<'ground, F, S>> {
        Steps::unmade(self.releasing, self.released, unmade)
    }

    fn installed(self) -> Listing<Settled<'ground, F, S>> {
        self.releasing.following(self.released, Ok(Installed))
    }
}

impl<'ground, F: Files, S: Store> Fetching<'ground, F, S> {
    fn fetched(self, fetched: Option<Ran>) -> Fetched<'ground, F, S> {
        let steps = self.steps;
        match Installing::ran(fetched, InstallStep::Fetch) {
            Ok(_printed) => {
                let add = WorktreeAdd {
                    checkout: steps.checkout.inner().clone(),
                    directory: steps.releasing.repository.inner().clone(),
                };
                Fetched::Adding(Adding { add, steps })
            }
            Err(unmade) => Fetched::Following(steps.failed(unmade)),
        }
    }
}

impl<'ground, F: Files, S: Store> Adding<'ground, F, S> {
    fn added(self, added: Option<Ran>) -> Added<'ground, F, S> {
        let steps = self.steps;
        match Installing::ran(added, InstallStep::Checkout) {
            Ok(_printed) => {
                let install =
                    Install { package: Location::from(Installing::PACKAGE), directory: steps.checkout.inner().clone() };
                Added::Building(Building { install, steps })
            }
            Err(unmade) => Added::Following(steps.failed(unmade)),
        }
    }
}

impl<'ground, F: Files, S: Store> Building<'ground, F, S> {
    fn built(self, built: Option<Ran>) -> Cleaning<'ground, F, S> {
        let steps = self.steps;
        let removal = WorktreeRemove::Forced {
            checkout: steps.checkout.inner().clone(),
            directory: steps.releasing.repository.inner().clone(),
        };
        Cleaning { removal, built: Installing::ran(built, InstallStep::Build), steps }
    }
}

impl<'ground, F: Files, S: Store> Cleaning<'ground, F, S> {
    fn cleaned(self, removed: Option<Ran>) -> Cleaned<'ground, F, S> {
        let Cleaning { built, steps, .. } = self;
        match built.and(Installing::ran(removed, InstallStep::Unchecked)) {
            Ok(_printed) => {
                let hooks = HookInstall { directory: steps.releasing.ground.workspace().inner().clone() };
                Cleaned::Hooking(Hooking { hooks, steps })
            }
            Err(unmade) => Cleaned::Following(steps.failed(unmade)),
        }
    }
}

impl<'ground, F: Files, S: Store> Hooking<'ground, F, S> {
    fn hooked(self, hooked: Option<Ran>) -> Listing<Settled<'ground, F, S>> {
        match Installing::ran(hooked, InstallStep::Hooks) {
            Ok(_printed) => self.steps.installed(),
            Err(unmade) => self.steps.failed(unmade),
        }
    }
}
