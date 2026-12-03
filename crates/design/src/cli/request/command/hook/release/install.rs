use file_ports::Location;

use cargo_ports::Install;
use design_ports::HookInstall;
use dispatch_ports::{Printed, Ran};
use git_ports::{Fetch, WorktreeAdd, WorktreeRemove};
use machine::{Make, Next, Refusal, Written, steps};

use super::super::super::reconciling::Observing as Listing;
use super::landing::{Holding, Installed, Released, Releasing, Settled, Unmade};
use crate::cli::request::{Complaint, Given, InstallStep, Kept, Place};
use newtype::Wrapping;

#[derive(Clone, Copy, Debug)]
pub(super) struct Installing;

#[derive(Debug)]
pub(super) struct Steps<'ground> {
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

impl Installing {
    const PACKAGE: &'static str = "crates/lint";
    const CHECKOUT: &'static str = "install-";

    pub(super) fn started(releasing: Releasing<'_>, released: Result<Released, Holding>) -> Begun<'_> {
        let scratch = releasing.ground.kept(Kept::Agents);
        let named = Given::new(Location::from(format!("{}{}", Self::CHECKOUT, releasing.pull)));
        let checkout = scratch.joined(&named);
        let fetch = Fetch { directory: releasing.repository.inner().clone() };
        Begun { scratch: Make(scratch.file()), fetch, steps: Steps { releasing, released, checkout } }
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

#[steps]
impl<'ground> Steps<'ground> {
    fn failed(self, unmade: Unmade) -> Listing<Settled<'ground>> {
        self.releasing.following(self.released, Err(unmade))
    }

    fn installed(self) -> Listing<Settled<'ground>> {
        self.releasing.following(self.released, Ok(Installed))
    }

    #[asks(scratch: Make, fetch: Fetch)]
    pub(super) fn begun(
        steps: Steps<'ground>,
        made: Result<Written, Refusal>,
        fetched: Option<Ran>,
    ) -> Fetched<'ground> {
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

    #[asks(add: WorktreeAdd)]
    pub(super) fn adding(steps: Steps<'ground>, added: Option<Ran>) -> Added<'ground> {
        match Installing::ran(added, InstallStep::Checkout) {
            Ok(_printed) => {
                let install =
                    Install { package: Location::from(Installing::PACKAGE), directory: steps.checkout.inner().clone() };
                Added::Building(Building { install, steps })
            }
            Err(unmade) => Added::Following(steps.failed(unmade)),
        }
    }

    #[asks(install: Install)]
    pub(super) fn building(steps: Steps<'ground>, built: Option<Ran>) -> Cleaning<'ground> {
        let removal = WorktreeRemove::Forced {
            checkout: steps.checkout.inner().clone(),
            directory: steps.releasing.repository.inner().clone(),
        };
        Cleaning { removal, built: Installing::ran(built, InstallStep::Build), steps }
    }

    #[asks(removal: WorktreeRemove)]
    pub(super) fn cleaning(
        built: Result<Printed, Unmade>,
        steps: Steps<'ground>,
        removed: Option<Ran>,
    ) -> Cleaned<'ground> {
        match built.and(Installing::ran(removed, InstallStep::Unchecked)) {
            Ok(_printed) => {
                let hooks = HookInstall { directory: steps.releasing.ground.workspace().inner().clone() };
                Cleaned::Hooking(Hooking { hooks, steps })
            }
            Err(unmade) => Cleaned::Following(steps.failed(unmade)),
        }
    }

    #[asks(hooks: HookInstall)]
    pub(super) fn hooking(steps: Steps<'ground>, hooked: Option<Ran>) -> Listing<Settled<'ground>> {
        match Installing::ran(hooked, InstallStep::Hooks) {
            Ok(_printed) => steps.installed(),
            Err(unmade) => steps.failed(unmade),
        }
    }
}
