use std::fmt;
use std::path::{Component, Path, PathBuf};

use invariants::Ignoring;
use newtype::{Deserialize, Newtype};

use super::ignored::Ignored;

#[derive(Newtype, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Place(PathBuf);

#[derive(Newtype, Deserialize, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Given(PathBuf);

impl Place {
    #[must_use]
    pub fn joined(&self, below: &Given) -> Place {
        Place(self.0.join(&below.0))
    }

    #[must_use]
    pub fn normalised(&self) -> Place {
        Place(self.0.components().fold(PathBuf::new(), |resolved, component| match component {
            Component::ParentDir => resolved.parent().map(Path::to_path_buf).unwrap_or(resolved),
            Component::CurDir => resolved,
            Component::Prefix(_) | Component::RootDir | Component::Normal(_) => resolved.join(component),
        }))
    }

    #[must_use]
    pub fn rendered(&self, home: &Place) -> Given {
        Given(self.0.strip_prefix(&home.0).ignoring(Ignored::Outside).unwrap_or(&self.0).to_path_buf())
    }

    #[must_use]
    pub fn spec_file(&self) -> Option<&Place> {
        self.0.extension().filter(|extension| *extension == Given::SPEC).map(|_spec| self)
    }

    #[must_use]
    pub fn under(&self, root: &Place) -> Option<&Place> {
        self.0.starts_with(&root.0).then_some(self)
    }

    #[must_use]
    pub fn parent(&self) -> Option<Place> {
        self.0.parent().map(|above| Place(above.to_path_buf()))
    }
}

impl Place {
    #[must_use]
    pub fn file(&self) -> machine::File {
        machine::File::new(self.0.clone())
    }

    #[must_use]
    pub fn ancestors(&self) -> Vec<Place> {
        self.0.ancestors().map(|above| Place(above.to_path_buf())).collect()
    }
}

impl Given {
    const SPEC: &'static str = "md";

    #[must_use]
    pub fn absolute(&self) -> Option<Place> {
        self.0.is_absolute().then(|| Place(self.0.clone()))
    }

    #[must_use]
    pub fn spec(&self, project: &impl fmt::Display) -> Given {
        Given(self.0.join(project.to_string()).with_extension(Given::SPEC))
    }
}
