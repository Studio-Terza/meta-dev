use file_ports::{Location, Naming, Text};
use git_ports::Repository;
use json_derive::{Foreign, Ours};
use machine::Refusal;
use toml_ports::Toml;

#[derive(Foreign, Debug, serde::Deserialize, PartialEq, Eq)]
pub(crate) struct Configured {
    checkout: Option<Location>,
    repository: Option<Repository>,
    specs: Option<Location>,
}

#[derive(Ours, serde::Serialize, Clone, Copy, Debug)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Typed {
    Local,
    Spec,
}

impl Configured {
    const SPEC: &'static str = "toml";

    pub(crate) fn read(local: &Location, text: &Text) -> Result<Configured, Refusal> {
        let read = text.decoded::<Toml, Configured>();
        read.map_err(|unread| Refusal::said(format_args!("{}: {unread}", local.display())))
    }

    pub(crate) fn spec<'file>(&self, home: &Location, file: &'file Location) -> Option<&'file Location> {
        let beside = file.parent() == Some(home.join(self.specs.clone()?));
        let spec = beside && file.name(Naming::Extension) == Some(Location::from(Configured::SPEC));
        spec.then_some(file)
    }
}
