use crate::{Bytes, Location, Size};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Filed {
    path: Location,
    size: Size,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Directory(Location);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Removed(Location);

impl Filed {
    pub(crate) fn holding(path: &Location, bytes: &Bytes) -> Filed {
        Filed { path: path.clone(), size: Size::from(bytes) }
    }

    pub(crate) fn sized(path: &Location, size: Size) -> Filed {
        Filed { path: path.clone(), size }
    }

    #[must_use]
    pub fn size(&self) -> Size {
        self.size
    }
}

impl Directory {
    pub(crate) fn at(path: &Location) -> Directory {
        Directory(path.clone())
    }
}

impl Removed {
    pub(crate) fn at(path: &Location) -> Removed {
        Removed(path.clone())
    }
}
