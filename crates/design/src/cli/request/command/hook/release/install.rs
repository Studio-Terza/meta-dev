use std::path::Path;

use design_messages::PullNumber;
use dispatch_ports::Ran;
use file_ports::{Bytes, Filed, Files, Kind};
use json_ports::{Fields, Json, Opaque};
use store_ports::Store;
use timer_ports::Timeout;

use super::super::super::Ground;
use super::super::super::crew::{Asked, Cut, Tape};
use crate::cli::request::ignored::Ignored;
use crate::cli::request::{InstallStep, Item, Kept};
use invariants::Ignoring;
use newtype::{Ours, Wrapping};

#[derive(Clone, Copy, Debug)]
pub struct Installing {
    pull: PullNumber,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unmade {
    step: InstallStep,
    said: Option<String>,
}

impl From<InstallStep> for Unmade {
    fn from(step: InstallStep) -> Unmade {
        Unmade { step, said: None }
    }
}

#[derive(Debug, serde::Deserialize)]
struct Printed {
    hooks: Opaque,
}

#[derive(Debug, Default, serde::Deserialize, serde::Serialize, Ours)]
struct Configured {
    #[serde(default)]
    hooks: Opaque,
    #[serde(flatten)]
    rest: Fields,
}

impl Installing {
    const GIT: &'static str = "git";
    const CARGO: &'static str = "cargo";
    const DESIGN: &'static str = "design";
    const CHECKOUT: &'static str = "install-";
    const HERE: &'static str = ".";
    const QUICK: Timeout = Timeout::new(120);
    const BUILD: Timeout = Timeout::new(20 * 60);

    pub fn new(pull: PullNumber) -> Installing {
        Installing { pull }
    }

    pub fn installed<F: Files, S: Store>(
        self,
        ground: &Ground<'_, F, S>,
        tape: &Tape<'_>,
    ) -> Result<Result<Filed, Unmade>, Asked> {
        let local = ground.local();
        let placed = match (ground.prepared(tape.scratch()), local.checkout) {
            (Err(_unmade), _) => Err(Unmade::from(InstallStep::Checkout)),
            (Ok(_scratch), None) => Err(Unmade::from(InstallStep::Unplaced)),
            (Ok(_scratch), Some(checkout)) => Ok(ground.resolved(checkout.as_ref())),
        };
        let printed = match placed {
            Ok(checkout) => Cut::settled(self.printed(tape, ground.workspace(), &checkout))?,
            Err(unmade) => Err(unmade),
        };
        Ok(printed.and_then(|hooks| Self::hooked(ground, hooks).ok_or(Unmade::from(InstallStep::Settings))))
    }

    fn printed(self, tape: &Tape<'_>, workspace: &Path, repository: &Path) -> Result<Opaque, Cut<Unmade>> {
        let checkout = workspace.join(Kept::Agents.within()).join(format!("{}{}", Self::CHECKOUT, self.pull));
        let path = checkout.to_string_lossy();
        let quick = |program, arguments: &[&str], directory, step| {
            Self::ran(tape, program, arguments, directory, Self::QUICK, step)?.map_err(Cut::Failed)
        };
        quick(Self::GIT, &["fetch", "origin", "main"], repository, InstallStep::Fetch)?;
        quick(Self::GIT, &["worktree", "add", "--detach", &path, "origin/main"], repository, InstallStep::Checkout)?;
        let installed = ["install", "--path", "crates/design", "--locked", "--force"];
        let built = Self::ran(tape, Self::CARGO, &installed, &checkout, Self::BUILD, InstallStep::Build)?;
        let removing = ["worktree", "remove", "--force", &path];
        let removed = Self::ran(tape, Self::GIT, &removing, repository, Self::QUICK, InstallStep::Unchecked)?;
        built.and(removed).map_err(Cut::Failed)?;
        let settings = ["--workspace", Self::HERE, "hook", "--settings"];
        let printed = quick(Self::DESIGN, &settings, workspace, InstallStep::Print)?;
        let read: Printed = Json::read(&printed).map_err(|_unprinted| Cut::Failed(Unmade::from(InstallStep::Print)))?;
        Ok(read.hooks)
    }

    fn ran(
        tape: &Tape<'_>,
        program: &'static str,
        arguments: &[&str],
        directory: &Path,
        timeout: Timeout,
        step: InstallStep,
    ) -> Result<Result<String, Unmade>, Asked> {
        let ran = tape.spoke(program, arguments, directory, timeout)?;
        let said = ran.as_ref().and_then(Ran::complained).map(|complained| complained.clone().into_inner());
        Ok(ran
            .as_ref()
            .and_then(Ran::succeeded)
            .map(|printed| AsRef::<str>::as_ref(printed).to_owned())
            .ok_or(Unmade { step, said: said.filter(|text| !text.is_empty()) }))
    }

    pub fn item(self, unmade: &Unmade) -> Item {
        let pull = self.pull;
        Item::uninstalled(pull.into_inner(), unmade.step, unmade.said.clone())
    }

    fn hooked<F: Files, S: Store>(ground: &Ground<'_, F, S>, hooks: Opaque) -> Option<Filed> {
        let file = ground.kept(Kept::Settings);
        let configured: Configured = match ground.kind(&file) {
            Kind::Missing => Configured::default(),
            Kind::File | Kind::Directory | Kind::Link => {
                let text = ground.files().read_text(&file).ignoring(Ignored::Unhooked)?;
                Json::read(text.as_ref()).ignoring(Ignored::Unhooked)?
            }
        };
        let written = Json::Pretty.written(&Configured { hooks, rest: configured.rest }).ignoring(Ignored::Unhooked)?;
        ground.prepared(file.parent()?).ignoring(Ignored::Unhooked)?;
        ground.files().write(&file, Bytes::new(format!("{written}\n").into_bytes())).ignoring(Ignored::Unhooked)
    }
}
