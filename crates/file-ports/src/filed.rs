use crate::Location;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Filed(Location);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Directory(Location);

impl Filed {
    pub(crate) fn at(path: &Location) -> Filed {
        Filed(path.clone())
    }
}

impl Directory {
    pub(crate) fn at(path: &Location) -> Directory {
        Directory(path.clone())
    }
}
