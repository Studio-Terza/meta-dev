use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use invariants::Ignoring;
use toml_ports::{Toml, TomlFailure};

use super::ignored::Ignored;

#[derive(Debug, Default, serde::Deserialize)]
pub struct Local {
    pub checkout: Option<Rooted>,
    pub queue: Option<Rooted>,
    pub specs: Option<Rooted>,
}

#[derive(serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Rooted(PathBuf);

impl Local {
    pub fn written(text: &str) -> Local {
        Local::read(text).ignoring(Ignored::Unconfigured).unwrap_or_default()
    }

    pub fn read(text: &str) -> Result<Local, TomlFailure> {
        Toml::read(text)
    }
}

impl AsRef<Path> for Rooted {
    fn as_ref(&self) -> &Path {
        &self.0
    }
}

impl Rooted {
    const SPEC: &'static str = "md";

    pub fn spec(&self, project: &str) -> PathBuf {
        self.0.join(project).with_extension(Rooted::SPEC)
    }

    pub fn project(file: &Path) -> Option<&OsStr> {
        file.extension().filter(|extension| *extension == Rooted::SPEC).and_then(|_extension| file.file_stem())
    }
}
