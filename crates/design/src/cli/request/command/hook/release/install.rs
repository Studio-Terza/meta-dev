use std::path::PathBuf;

use cargo_ports::Install;
use design_messages::PullNumber;
use design_ports::HookInstall;
use dispatch_ports::{Command, Printed, Ran};
use file_ports::Files;
use git_ports::{Fetch, WorktreeAdd, WorktreeRemove};
use store_ports::Store;
use timer_ports::Timeout;

use super::super::super::Ground;
use super::super::super::crew::{Asked, Cut, Tape};
use crate::cli::request::{Complaint, Given, InstallStep, Item, Kept, Place};
use newtype::Wrapping;

#[derive(Clone, Copy, Debug)]
pub struct Installing {
    pull: PullNumber,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Installed;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unmade {
    step: InstallStep,
    said: Option<Complaint>,
}

impl From<InstallStep> for Unmade {
    fn from(step: InstallStep) -> Unmade {
        Unmade { step, said: None }
    }
}

impl Installing {
    const PACKAGE: &'static str = "crates/design";
    const CHECKOUT: &'static str = "install-";
    const QUICK: Timeout = Timeout::new(120);
    const BUILD: Timeout = Timeout::new(20 * 60);

    pub fn new(pull: PullNumber) -> Installing {
        Installing { pull }
    }

    pub fn installed<F: Files, S: Store>(
        self,
        ground: &Ground<'_, F, S>,
        tape: &Tape<'_>,
    ) -> Result<Result<Installed, Unmade>, Asked> {
        let local = ground.local();
        let placed = match (ground.prepared(tape.scratch()), local.checkout) {
            (Err(_unmade), _) => Err(Unmade::from(InstallStep::Checkout)),
            (Ok(_scratch), None) => Err(Unmade::from(InstallStep::Unplaced)),
            (Ok(_scratch), Some(checkout)) => Ok(ground.resolved(&checkout)),
        };
        match placed {
            Ok(checkout) => Cut::settled(self.hooked(tape, ground.workspace(), &checkout)),
            Err(unmade) => Ok(Err(unmade)),
        }
    }

    fn hooked(self, tape: &Tape<'_>, workspace: &Place, repository: &Place) -> Result<Installed, Cut<Unmade>> {
        let named = Given::new(PathBuf::from(format!("{}{}", Self::CHECKOUT, self.pull)));
        let checkout = workspace.joined(&Kept::Agents.within()).joined(&named);
        Self::ran(tape, &Fetch, repository, Self::QUICK, InstallStep::Fetch)?.map_err(Cut::Failed)?;
        let added = WorktreeAdd { checkout: checkout.inner().clone() };
        Self::ran(tape, &added, repository, Self::QUICK, InstallStep::Checkout)?.map_err(Cut::Failed)?;
        let installed = Install { package: PathBuf::from(Self::PACKAGE) };
        let built = Self::ran(tape, &installed, &checkout, Self::BUILD, InstallStep::Build)?;
        let removing = WorktreeRemove::Forced { checkout: checkout.inner().clone() };
        let removed = Self::ran(tape, &removing, repository, Self::QUICK, InstallStep::Unchecked)?;
        built.and(removed).map_err(Cut::Failed)?;
        Self::ran(tape, &HookInstall, workspace, Self::QUICK, InstallStep::Hooks)?.map_err(Cut::Failed)?;
        Ok(Installed)
    }

    fn ran<Spoken: Command<Answer = Option<Ran>>>(
        tape: &Tape<'_>,
        command: &Spoken,
        directory: &Place,
        timeout: Timeout,
        step: InstallStep,
    ) -> Result<Result<Printed, Unmade>, Asked> {
        let ran = tape.spoke(command, directory, timeout)?;
        let said = ran.as_ref().and_then(Ran::complained).filter(|complained| !complained.inner().is_empty());
        let complaint = said.map(|complained| Complaint::new(complained.inner().clone()));
        Ok(ran.as_ref().and_then(Ran::succeeded).cloned().ok_or(Unmade { step, said: complaint }))
    }

    pub fn item(self, unmade: &Unmade) -> Item {
        let pull = self.pull;
        Item::uninstalled(pull, unmade.step, unmade.said.clone())
    }
}
