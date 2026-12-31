use file_ports::{Location, Naming, Root, Text};
use git_ports::Repository;
use invariants::Ignoring;
use json_derive::{Foreign, Ours};
use machine::Refusal;
use toml_ports::{Toml, TomlFailure};

use crate::ignored::Ignored;
use crate::spec::Spec;

#[derive(Foreign, Debug, Default, serde::Deserialize, PartialEq, Eq)]
pub(crate) struct Configured {
    checkout: Option<Location>,
    repository: Option<Repository>,
    specs: Option<Location>,
}

#[derive(Ours, serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Typed {
    Local,
    Spec,
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum Unread {
    #[error("it cannot be read back: {0}")]
    Unreadable(#[source] Refusal),
    #[error(transparent)]
    Toml(TomlFailure),
}

impl Configured {
    const SPEC: &'static str = "toml";

    pub(crate) fn read(local: Result<Text, Refusal>) -> Configured {
        let text = local.ignoring(Ignored::Unconfigured);
        let configured = text.and_then(|written| written.decoded::<Toml, Configured>().ignoring(Ignored::Unconfigured));
        configured.unwrap_or_default()
    }

    pub(crate) fn typed(&self, home: &Root, file: &Location) -> Option<Typed> {
        let beside = self.specs.as_ref().is_some_and(|specs| file.parent() == Some(home.joined(specs)));
        let spec = beside && file.name(Naming::Extension) == Some(Location::from(Configured::SPEC));
        spec.then_some(Typed::Spec)
    }
}

impl Typed {
    pub(crate) fn reread(self, read: Result<Text, Refusal>) -> Result<Typed, Unread> {
        let text = read.map_err(Unread::Unreadable)?;
        match self {
            Typed::Local => text.decoded::<Toml, Configured>().map(|_local| self).map_err(Unread::Toml),
            Typed::Spec => text.decoded::<Toml, Spec>().map(|_spec| self).map_err(Unread::Toml),
        }
    }
}
