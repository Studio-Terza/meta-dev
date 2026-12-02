use std::path::{Path, PathBuf};

use crate::{Bytes, Size};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Filed {
    path: PathBuf,
    size: Size,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Directory(PathBuf);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Removed(PathBuf);

impl Filed {
    pub(crate) fn holding(path: &Path, bytes: &Bytes) -> Filed {
        Filed { path: path.to_path_buf(), size: Size::from(bytes) }
    }

    pub(crate) fn sized(path: &Path, size: Size) -> Filed {
        Filed { path: path.to_path_buf(), size }
    }

    #[must_use]
    pub fn size(&self) -> Size {
        self.size
    }
}

impl Directory {
    pub(crate) fn at(path: &Path) -> Directory {
        Directory(path.to_path_buf())
    }
}

impl Removed {
    pub(crate) fn at(path: &Path) -> Removed {
        Removed(path.to_path_buf())
    }
}
