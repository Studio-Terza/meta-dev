use file_ports::{Location, Size};
use newtype::Wrapping;

use crate::{Cursor, SessionId};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Session {
    stem: SessionId,
    file: Location,
    size: Size,
}

impl Session {
    pub(crate) fn found(stem: SessionId, file: Location, size: Size) -> Session {
        Session { stem, file, size }
    }

    #[must_use]
    pub fn stem(&self) -> &SessionId {
        &self.stem
    }

    #[must_use]
    pub fn unread(&self, cursor: Cursor) -> Option<Cursor> {
        (self.size.into_inner() > cursor.into_inner().position()).then_some(cursor)
    }
}

impl AsRef<Location> for Session {
    fn as_ref(&self) -> &Location {
        &self.file
    }
}
