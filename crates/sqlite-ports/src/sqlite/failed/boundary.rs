use rusqlite::Error;
use rusqlite::ffi::SQLITE_CONSTRAINT_FOREIGNKEY;
use store_ports::{Cause, StoreFailure};

#[derive(Debug)]
pub(in super::super) struct Unopened(Error);

#[derive(Debug)]
pub(in super::super) struct Unexecuted(Error);

#[derive(Debug)]
pub(in super::super) struct Unbuilt(Error);

impl Unexecuted {
    fn kinded(extended: Option<i32>, failed: &Error) -> StoreFailure {
        match extended {
            Some(SQLITE_CONSTRAINT_FOREIGNKEY) => StoreFailure::Referenced(Cause::told(failed)),
            Some(_) | None => StoreFailure::Statement(Cause::told(failed)),
        }
    }
}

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
    fn from(failed: Unexecuted) -> StoreFailure {
        let extended = failed.0.sqlite_error().map(|error| error.extended_code);
        Unexecuted::kinded(extended, &failed.0)
    }
}

impl From<Unbuilt> for StoreFailure {
    fn from(failed: Unbuilt) -> StoreFailure {
        StoreFailure::Rebuild(Cause::told(&failed.0))
    }
}
