use rusqlite::Error;
use rusqlite::ffi::SQLITE_CONSTRAINT_FOREIGNKEY;
use store_ports::{Cause, ColumnFailure, StoreFailure};

#[derive(Debug)]
pub(super) struct Unopened(Error);

#[derive(Debug)]
pub(super) struct Unexecuted(Error);

#[derive(Debug)]
pub(super) struct Unbuilt(Error);

impl From<Error> for Unopened {
    fn from(failed: Error) -> Unopened {
        Unopened(failed)
    }
}

impl From<Error> for Unexecuted {
    fn from(failed: Error) -> Unexecuted {
        Unexecuted(failed)
    }
}

impl From<Error> for Unbuilt {
    fn from(failed: Error) -> Unbuilt {
        Unbuilt(failed)
    }
}

impl From<Unopened> for StoreFailure {
    fn from(failed: Unopened) -> StoreFailure {
        StoreFailure::Open(Cause::told(&failed.0))
    }
}

impl From<Unexecuted> for StoreFailure {
    fn from(Unexecuted(failed): Unexecuted) -> StoreFailure {
        let told = Cause::told(&failed);
        match (&failed, failed.sqlite_error().map(|error| error.extended_code)) {
            (Error::InvalidColumnType(..) | Error::FromSqlConversionFailure(..), _) => {
                StoreFailure::from(ColumnFailure::Mistyped)
            }
            (_, Some(SQLITE_CONSTRAINT_FOREIGNKEY)) => StoreFailure::Referenced(told),
            (_, Some(_) | None) => StoreFailure::Statement(told),
        }
    }
}

impl From<Unbuilt> for StoreFailure {
    fn from(failed: Unbuilt) -> StoreFailure {
        StoreFailure::Rebuild(Cause::told(&failed.0))
    }
}
