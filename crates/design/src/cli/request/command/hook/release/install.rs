use std::path::PathBuf;

use cargo_ports::Install;
use design_ports::HookInstall;
use dispatch_ports::{Printed, Ran};
use git_ports::{Fetch, WorktreeAdd, WorktreeRemove};
use machine::{Make, Next, Refusal, State, Written};

use super::follow::Listing;
use super::landing::{Holding, Installed, Released, Releasing, Settled, Unmade};
use crate::cli::request::{Complaint, Given, InstallStep, Kept, Place};
use newtype::Wrapping;

#[derive(Clone, Copy, Debug)]
pub(super) struct Installing;

#[derive(Debug)]
struct Steps<'ground> {
    releasing: Releasing<'ground>,
    released: Result<Released, Holding>,
    checkout: Place,
}

#[derive(Next, Debug)]
pub(super) enum Fetched<'ground> {
    Following(Listing<Settled<'ground>>),
    Adding(Adding<'ground>),
}

#[derive(Next, Debug)]
pub(super) enum Added<'ground> {
    Following(Listing<Settled<'ground>>),
    Building(Building<'ground>),
}

#[derive(Next, Debug)]
pub(super) enum Cleaned<'ground> {
    Following(Listing<Settled<'ground>>),
    Hooking(Hooking<'ground>),
}

#[derive(State, Debug)]
#[state(to = Fetched<'ground>, by = Begun::fetched)]
pub(super) struct Begun<'ground> {
    #[asks]
    asks: (Make, Fetch),
    steps: Steps<'ground>,
}

#[derive(State, Debug)]
#[state(to = Added<'ground>, by = Adding::added)]
pub(super) struct Adding<'ground> {
    #[asks]
    add: WorktreeAdd,
    steps: Steps<'ground>,
}

#[derive(State, Debug)]
#[state(to = Cleaning<'ground>, by = Building::built)]
pub(super) struct Building<'ground> {
    #[asks]
    install: Install,
    steps: Steps<'ground>,
}

#[derive(State, Debug)]
#[state(to = Cleaned<'ground>, by = Cleaning::cleaned)]
pub(super) struct Cleaning<'ground> {
    #[asks]
    removal: WorktreeRemove,
    built: Result<Printed, Unmade>,
    steps: Steps<'ground>,
}

#[derive(State, Debug)]
#[state(to = Listing<Settled<'ground>>, by = Hooking::hooked)]
pub(super) struct Hooking<'ground> {
    #[asks]
    hooks: HookInstall,
    steps: Steps<'ground>,
}

impl Installing {
    const PACKAGE: &'static str = "crates/design";
    const CHECKOUT: &'static str = "install-";

    pub(super) fn begun(releasing: Releasing<'_>, released: Result<Released, Holding>) -> Begun<'_> {
        let scratch = releasing.ground.kept(Kept::Agents);
        let named = Given::new(PathBuf::from(format!("{}{}", Self::CHECKOUT, releasing.pull)));
        let checkout = scratch.joined(&named);
        let fetch = Fetch { directory: releasing.repository.inner().clone() };
        Begun { asks: (Make(scratch.file()), fetch), steps: Steps { releasing, released, checkout } }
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

impl<'ground> Steps<'ground> {
    fn failed(self, unmade: Unmade) -> Listing<Settled<'ground>> {
        self.releasing.following(self.released, Err(unmade))
    }

    fn installed(self) -> Listing<Settled<'ground>> {
        self.releasing.following(self.released, Ok(Installed))
    }
}

impl<'ground> Begun<'ground> {
    fn fetched(self, (made, fetched): (Result<Written, Refusal>, Option<Ran>)) -> Fetched<'ground> {
        let steps = self.steps;
        let ready = made.map_err(|_unmade| Unmade::from(InstallStep::Checkout));
        match ready.and_then(|_made| Installing::ran(fetched, InstallStep::Fetch)) {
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

impl<'ground> Adding<'ground> {
    fn added(self, added: Option<Ran>) -> Added<'ground> {
        let steps = self.steps;
        match Installing::ran(added, InstallStep::Checkout) {
            Ok(_printed) => {
                let install =
                    Install { package: PathBuf::from(Installing::PACKAGE), directory: steps.checkout.inner().clone() };
                Added::Building(Building { install, steps })
            }
            Err(unmade) => Added::Following(steps.failed(unmade)),
        }
    }
}

impl<'ground> Building<'ground> {
    fn built(self, built: Option<Ran>) -> Cleaning<'ground> {
        let steps = self.steps;
        let removal = WorktreeRemove::Forced {
            checkout: steps.checkout.inner().clone(),
            directory: steps.releasing.repository.inner().clone(),
        };
        Cleaning { removal, built: Installing::ran(built, InstallStep::Build), steps }
    }
}

impl<'ground> Cleaning<'ground> {
    fn cleaned(self, removed: Option<Ran>) -> Cleaned<'ground> {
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

impl<'ground> Hooking<'ground> {
    fn hooked(self, hooked: Option<Ran>) -> Listing<Settled<'ground>> {
        match Installing::ran(hooked, InstallStep::Hooks) {
            Ok(_printed) => self.steps.installed(),
            Err(unmade) => self.steps.failed(unmade),
        }
    }
}
